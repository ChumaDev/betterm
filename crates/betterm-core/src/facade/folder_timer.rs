//! The folder sync timer: one pass, then a wait for the next one (ADR 0007, item 21; ADR 0011, D12). The timer owns no task.
//! The caller awaits `cycle` in a loop of its own, and any other task asks for a pass through a [`SyncTrigger`].

use std::sync::Arc;
use std::time::Duration;

use betterm_sync::SyncBackend;
use tokio::sync::Notify;

use super::Betterm;
use super::folder_pass::FolderSyncPass;
use super::sync_retry::{Next, PROPOSED_RETRY, RetryPolicy, decide, decide_missing};
use crate::error::{CoreError, ErrorCode};

/// The longest a pass may run before the timer counts it as unreachable (ADR 0011, D12). A folder that stops answering
/// cannot hold the timer for longer than this. The value is an implementer decision.
pub const PASS_DEADLINE: Duration = Duration::from_secs(120);

/// The idle wait after a pass that succeeded and left nothing missing: one minute, so a change made on another device reaches
/// this one within about a minute of its pass. The value is an implementer decision (ADR 0011, D12).
pub const SYNC_IDLE: Duration = Duration::from_secs(60);

/// Runs folder passes one after another, and waits between them.
pub struct FolderSyncTimer {
    policy: RetryPolicy,
    idle: Duration,
    seed: u64,
    retries: u32,
    missing_retries: u32,
    pass_deadline: Duration,
    wake: Arc<Notify>,
}

/// Asks a timer for a pass from any task, while the timer waits. Clones share the timer's wait.
#[derive(Clone)]
pub struct SyncTrigger(Arc<Notify>);

impl SyncTrigger {
    /// Asks for a pass as soon as the timer is waiting. A trigger that arrives during a pass, or before the next wait,
    /// is stored once, so triggers coalesce into one pass.
    pub fn trigger(&self) {
        self.0.notify_one();
    }
}

impl FolderSyncTimer {
    /// A timer that waits `idle` after a successful pass. `seed` spreads the retries of this device from the others, and
    /// the caller takes it from the device's writer identifier.
    #[must_use]
    pub fn new(policy: RetryPolicy, idle: Duration, seed: u64) -> Self {
        Self {
            policy,
            idle,
            seed,
            retries: 0,
            missing_retries: 0,
            pass_deadline: PASS_DEADLINE,
            wake: Arc::new(Notify::new()),
        }
    }

    /// Sets the longest a pass may run before it counts as unreachable.
    #[must_use]
    pub fn with_pass_deadline(mut self, deadline: Duration) -> Self {
        self.pass_deadline = deadline;
        self
    }

    /// A handle that asks this timer for a pass. It can be held by any task while [`FolderSyncTimer::cycle`] waits.
    #[must_use]
    pub fn trigger_handle(&self) -> SyncTrigger {
        SyncTrigger(Arc::clone(&self.wake))
    }

    /// Runs one pass, then waits for the next step: a retry wait after an unreachable folder, or the idle interval. A
    /// trigger ends the wait early. A pass that runs past the deadline counts as unreachable. The outcome of the pass
    /// is returned after the wait.
    ///
    /// # Errors
    ///
    /// Returns the errors of [`Betterm::folder_sync_pass`], and `unreachable` for a pass past the deadline. The timer
    /// decides the next step from them, and it does not stop on them.
    pub async fn cycle(
        &mut self,
        betterm: &Betterm,
        backend: &impl SyncBackend,
    ) -> Result<FolderSyncPass, CoreError> {
        self.cycle_reporting(betterm, backend, |_| {}).await
    }

    /// As [`FolderSyncTimer::cycle`], and `report` sees the outcome of the pass before the wait starts. A caller that
    /// shows the outcome to a user needs it at once, and not when the wait ends.
    ///
    /// # Errors
    ///
    /// As [`FolderSyncTimer::cycle`].
    pub async fn cycle_reporting(
        &mut self,
        betterm: &Betterm,
        backend: &impl SyncBackend,
        report: impl FnOnce(&Result<FolderSyncPass, CoreError>),
    ) -> Result<FolderSyncPass, CoreError> {
        let outcome = self.pass(betterm, backend).await;
        report(&outcome);
        self.wait_after(&outcome).await;
        outcome
    }

    /// One pass, cut at the deadline.
    async fn pass(
        &self,
        betterm: &Betterm,
        backend: &impl SyncBackend,
    ) -> Result<FolderSyncPass, CoreError> {
        // The deadline cuts the awaiting task. A call it had started may still finish after the cut, and then it overlaps the
        // next pass at the storage level, which is safe to repeat (ARCHITECTURE section 10).
        match tokio::time::timeout(self.pass_deadline, betterm.sync_pass(backend)).await {
            Ok(outcome) => outcome,
            Err(_elapsed) => Err(CoreError::of(ErrorCode::Unreachable)),
        }
    }

    /// Decides the next step from an outcome and waits for it. A trigger that arrives during the wait ends it.
    async fn wait_after(&mut self, outcome: &Result<FolderSyncPass, CoreError>) {
        // A failed pass follows the rule for an unreachable folder. A pass that succeeded but left a head missing waits on
        // its own count, and a pass with nothing missing ends both counts (ADR 0007, item 21).
        let (next, retries, missing_retries) = match outcome {
            Err(error) => {
                let (next, retries) =
                    decide(self.policy, Some(error.code()), self.retries, self.seed);
                (next, retries, 0)
            }
            Ok(pass) if pass.manifest.missing > 0 => {
                let (next, missing_retries) =
                    decide_missing(self.policy, self.missing_retries, self.seed);
                (next, 0, missing_retries)
            }
            Ok(_) => (Next::Idle, 0, 0),
        };
        self.retries = retries;
        self.missing_retries = missing_retries;
        let wait = match next {
            Next::Retry(delay) => delay,
            Next::Idle => self.idle,
        };
        // A trigger that arrived during the pass is stored, so this wait ends at once and the next pass runs.
        let _ = tokio::time::timeout(wait, self.wake.notified()).await;
    }
}

impl Betterm {
    /// One step of the timer against the sync folder of this device: a pass, then the wait. When no folder is set, or the
    /// device's writer cannot be read, the step counts as an unreachable pass, so the timer waits before it tries again
    /// and does not spin. `report` sees the outcome before the wait starts.
    ///
    /// # Errors
    ///
    /// As [`FolderSyncTimer::cycle`], and `unreachable` when no sync folder is set.
    pub async fn sync_cycle(
        &self,
        timer: &mut FolderSyncTimer,
        report: impl FnOnce(&Result<FolderSyncPass, CoreError>),
    ) -> Result<FolderSyncPass, CoreError> {
        let outcome = match self.sync_backend() {
            Ok(backend) => timer.pass(self, &backend).await,
            Err(error) => Err(error),
        };
        report(&outcome);
        timer.wait_after(&outcome).await;
        outcome
    }

    /// The timer the shell runs: the proposed retry rule, the idle interval [`SYNC_IDLE`], and a jitter seed from the first
    /// eight bytes of this device's writer, so two devices do not retry in step.
    ///
    /// # Errors
    ///
    /// Returns the errors of the device's writer, which are `vault-io` when its file cannot be read or created.
    pub fn folder_sync_timer(&self) -> Result<FolderSyncTimer, CoreError> {
        let writer = self.device_writer()?;
        let [b0, b1, b2, b3, b4, b5, b6, b7, ..] = *writer.as_bytes();
        let seed = u64::from_le_bytes([b0, b1, b2, b3, b4, b5, b6, b7]);
        Ok(FolderSyncTimer::new(PROPOSED_RETRY, SYNC_IDLE, seed))
    }
}
