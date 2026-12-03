//! The host commands: list, add, update, remove, and the OpenSSH config import.

use betterm_core::{Betterm, CoreError, HostInput, HostView, ImportResult};
use tauri::State;

/// Lists the stored hosts.
#[tauri::command]
pub fn list_hosts(core: State<'_, Betterm>) -> Vec<HostView> {
    core.list_hosts()
}

/// Stores a host and returns its view.
#[tauri::command]
pub fn add_host(core: State<'_, Betterm>, input: HostInput) -> Result<HostView, CoreError> {
    core.add_host(input)
}

/// Removes a host and its secrets.
#[tauri::command]
pub fn remove_host(core: State<'_, Betterm>, host_id: String) -> Result<(), CoreError> {
    core.remove_host(&host_id)
}

/// Replaces the fields of a stored host and returns its view. A `null` secret in `input` keeps the stored one.
#[tauri::command]
pub fn update_host(
    core: State<'_, Betterm>,
    host_id: String,
    input: HostInput,
) -> Result<HostView, CoreError> {
    core.update_host(&host_id, input)
}

/// Imports the hosts of an OpenSSH config file. `path` is `null` for `.ssh/config` of the local user. The import
/// runs off the main thread, because it reads the config and its key files.
#[tauri::command]
pub async fn import_ssh_config(
    core: State<'_, Betterm>,
    path: Option<String>,
) -> Result<ImportResult, CoreError> {
    core.import_ssh_config(path.as_deref())
}
