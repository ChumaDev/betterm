//! Auto-lock in the shell (docs/DESIGN.md section 5.15). A thread checks the core's idle timer every few seconds. When the
//! core locks the vault, the webview gets an event, so the lock screen appears without a user action. The core closes
//! the open sessions before it locks (`Betterm::auto_lock`).

use std::thread;
use std::time::Duration;

use betterm_core::Betterm;
use tauri::{AppHandle, Emitter, Manager, Runtime};

use crate::sync_loop::SyncLoop;

/// The event the webview listens for when auto-lock has locked the vault. It carries no data.
pub const VAULT_LOCKED_EVENT: &str = "betterm://vault-locked";

/// How often the idle timer is checked. Auto-lock can fire up to this much late.
const CHECK_EVERY: Duration = Duration::from_secs(5);

/// Starts the check on its own thread. The thread lives as long as the app.
pub fn spawn<R: Runtime>(app: AppHandle<R>) {
    thread::spawn(move || {
        loop {
            thread::sleep(CHECK_EVERY);
            let core = app.state::<Betterm>();
            if tauri::async_runtime::block_on(core.auto_lock()) {
                // The sync loop stops first, as it does for a manual lock. The lock has already happened. If the event is
                // lost, the next UI action fails with vault-locked.
                app.state::<SyncLoop>().stop();
                let _ = app.emit(VAULT_LOCKED_EVENT, ());
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::VAULT_LOCKED_EVENT;

    #[test]
    fn the_event_name_is_the_one_the_webview_listens_for() {
        assert_eq!(VAULT_LOCKED_EVENT, "betterm://vault-locked");
    }
}
