//! The host commands: list, add, update, remove, the Quick connect targets, and the OpenSSH config import.

use betterm_core::{Betterm, CoreError, HostInput, HostView, ImportResult};
use tauri::State;

/// Lists the stored hosts. A vault that cannot be read is an error, not an empty list.
#[tauri::command]
pub fn list_hosts(core: State<'_, Betterm>) -> Result<Vec<HostView>, CoreError> {
    core.list_hosts()
}

/// Stages a Quick connect target: it is checked as a host and kept in memory, and nothing is saved. Returns its view,
/// whose id connects it.
#[tauri::command]
pub fn stage_quick_connect(
    core: State<'_, Betterm>,
    input: HostInput,
) -> Result<HostView, CoreError> {
    core.stage_quick_connect(input)
}

/// Forgets a staged Quick connect target. Forgetting one that is not staged does nothing.
#[tauri::command]
pub fn discard_quick_connect(core: State<'_, Betterm>, host_id: String) -> Result<(), CoreError> {
    core.discard_quick_connect(&host_id)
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
