//! The automatic sync loop of the shell (ADR 0011, D12). One task runs passes against the sync folder while the vault is open
//! and a folder is set. The shell starts it when the vault opens, when the folder changes, and when a join or a restore
//! succeeds. It stops it when the vault locks or auto-lock locks it. The timer, the retries and the idle wait are
//! betterm-core's: this module starts, stops and reports, and it reads no record.

use std::sync::{Mutex, MutexGuard, PoisonError};

use betterm_core::{Betterm, VaultStatus};
use tauri::async_runtime::JoinHandle;
use tauri::{AppHandle, Emitter, Manager, Runtime};

use crate::sync_view::SyncStatusView;

/// The event the webview listens for: one [`SyncStatusView`] for each automatic pass.
pub const SYNC_STATUS_EVENT: &str = "betterm://sync-status";

/// Holds the one task of the loop, so a start or a stop replaces it, and the outcome of the last pass. It is managed state.
pub struct SyncLoop {
    /// False for a loop that never starts. The command tests use it, so no pass runs behind them.
    enabled: bool,
    task: Mutex<Option<JoinHandle<()>>>,
    /// The outcome of the last automatic pass, so a screen that opens later still shows it.
    last: Mutex<Option<SyncStatusView>>,
}

impl Default for SyncLoop {
    fn default() -> Self {
        Self::new()
    }
}

impl SyncLoop {
    /// A loop that starts when it is asked to.
    #[must_use]
    pub fn new() -> Self {
        Self {
            enabled: true,
            task: Mutex::new(None),
            last: Mutex::new(None),
        }
    }

    /// A loop that never starts. Only the tests need it: no pass runs behind a command test.
    #[cfg(test)]
    #[must_use]
    pub fn detached() -> Self {
        Self {
            enabled: false,
            task: Mutex::new(None),
            last: Mutex::new(None),
        }
    }

    /// The outcome of the last automatic pass, or `None` when none has run since the app started.
    #[must_use]
    pub fn last_status(&self) -> Option<SyncStatusView> {
        self.last
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Stops the loop. A pass cut in the middle is safe to repeat (ARCHITECTURE section 10).
    pub fn stop(&self) {
        if let Some(task) = self.slot().take() {
            task.abort();
        }
    }

    /// Stops the loop, then starts it again when the vault is open and a sync folder is set. A started loop runs its first
    /// pass at once, so a new folder is used without waiting for the idle interval. Otherwise the loop stays stopped.
    pub fn restart<R: Runtime>(&self, app: &AppHandle<R>) {
        let mut slot = self.slot();
        if let Some(task) = slot.take() {
            task.abort();
        }
        if !self.enabled || !should_run(&app.state::<Betterm>()) {
            return;
        }
        *slot = Some(tauri::async_runtime::spawn(run(app.clone())));
    }

    fn slot(&self) -> MutexGuard<'_, Option<JoinHandle<()>>> {
        self.task.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn record(&self, view: &SyncStatusView) {
        *self.last.lock().unwrap_or_else(PoisonError::into_inner) = Some(view.clone());
    }
}

/// Whether a loop should run now: the vault is open, and a sync folder is set.
fn should_run(core: &Betterm) -> bool {
    matches!(core.vault_status(), VaultStatus::Unlocked)
        && matches!(core.sync_folder(), Ok(Some(_)))
}

/// The loop itself: a pass, then the wait the timer chose, for as long as the vault is open. A stop aborts it at its next
/// await. Each outcome is reported before the wait starts, so the webview shows it at once.
async fn run<R: Runtime>(app: AppHandle<R>) {
    let core = app.state::<Betterm>();
    let mut timer = match core.folder_sync_timer() {
        Ok(timer) => timer,
        Err(error) => {
            report(&app, SyncStatusView::of(&Err(error)));
            return;
        }
    };
    while should_run(&core) {
        let _ = core
            .sync_cycle(&mut timer, |outcome| {
                report(&app, SyncStatusView::of(outcome));
            })
            .await;
    }
}

/// Keeps the status for a screen that opens later, and tells the screens that are open now.
fn report<R: Runtime>(app: &AppHandle<R>, view: SyncStatusView) {
    app.state::<SyncLoop>().record(&view);
    let _ = app.emit(SYNC_STATUS_EVENT, view);
}

#[cfg(test)]
mod tests;
