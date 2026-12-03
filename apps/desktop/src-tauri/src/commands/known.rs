//! The Known hosts commands (DESIGN 5.13): list the stored host keys, reset one, and remove one.

use betterm_core::{Betterm, CoreError, KnownHostView};
use tauri::State;

/// Lists the stored host keys, the current ones and the replaced ones.
#[tauri::command]
pub fn list_known_hosts(core: State<'_, Betterm>) -> Vec<KnownHostView> {
    core.list_known_hosts()
}

/// Resets the saved key of a host, so that its next connection asks for the key again.
#[tauri::command]
pub fn reset_known_host(core: State<'_, Betterm>, known_id: String) -> Result<(), CoreError> {
    core.reset_known_host(&known_id)
}

/// Removes a stored host key, a current one or a replaced one.
#[tauri::command]
pub fn remove_known_host(core: State<'_, Betterm>, known_id: String) -> Result<(), CoreError> {
    core.remove_known_host(&known_id)
}
