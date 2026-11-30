//! The folder sync timer: one pass, then a wait for the next one (ADR 0007, item 21; ADR 0011, D12). The timer owns no
//! task. The caller awaits `cycle` in a loop of its own, so the caller decides where the loop runs and when it stops.

use std::time::Duration;

use betterm_sync::SyncBackend;
use tokio::sync::Notify;

use super::Betterm;
use super::folder_pass::FolderSyncPass;
use super::sync_retry::{Next, RetryPolicy, decide};
use crate::error::CoreError;

/// Runs folder passes one after another, and waits between them.
pub struct FolderSyncTimer {
    policy: RetryPolicy,
    idle: Duration,
    seed: u64,
    retries: u32,
    wake: Notify,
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
            wake: Notify::new(),
        }
    }

    /// Asks for a pass as soon as the timer is waiting. Triggers that arrive while a pass runs, or while the timer
    /// waits, coalesce into one pass, as ARCHITECTURE section 10 requires.
    pub fn trigger(&self) {
        self.wake.notify_one();
    }

    /// Runs one pass, then waits for the next step: a retry wait after an unreachable folder, or the idle interval. A
    /// trigger ends the wait early. The outcome of the pass is returned after the wait.
    ///
    /// # Errors
    ///
    /// Returns the errors of [`Betterm::folder_sync_pass`]. The timer decides the next step from them, and it does not
    /// stop on them.
    pub async fn cycle(
        &mut self,
        betterm: &Betterm,
        backend: &impl SyncBackend,
    ) -> Result<FolderSyncPass, CoreError> {
        let outcome = betterm.folder_sync_pass(backend).await;
        let failure = outcome.as_ref().err().map(CoreError::code);
        let (next, retries) = decide(self.policy, failure, self.retries, self.seed);
        self.retries = retries;
        let wait = match next {
            Next::Retry(delay) => delay,
            Next::Idle => self.idle,
        };
        // A trigger that arrived during the pass is stored, so this wait ends at once and the next pass runs.
        let _ = tokio::time::timeout(wait, self.wake.notified()).await;
        outcome
    }
}
