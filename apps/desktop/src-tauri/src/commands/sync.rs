//! The sync commands: the sync folder of this device, one sync pass, and joining the vault from the folder. Each one is a thin
//! wrapper over betterm-core. The folder path is local state and is never logged.

use std::path::PathBuf;

use betterm_core::{Betterm, CoreError, SecretString};
use tauri::State;

/// The result of one sync pass, as the sync screen shows it.
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncPassView {
    /// Records this device sent to the folder.
    pub records_pushed: usize,
    /// Records this device accepted from the folder.
    pub records_pulled: usize,
    /// Records refused: they do not verify, or a file under their name conflicts with them.
    pub records_refused: usize,
    /// Records that wait for a parent which has not arrived yet.
    pub records_pending: usize,
    /// Whether the folder holds a header that this vault can use.
    pub header_selected: bool,
}

/// The sync folder of this device, or `None` when none is set.
#[tauri::command]
pub fn get_sync_folder(core: State<'_, Betterm>) -> Result<Option<String>, CoreError> {
    Ok(core
        .sync_folder()?
        .map(|path| path.to_string_lossy().into_owned()))
}

/// Sets the sync folder of this device. The folder need not be reachable now.
#[tauri::command]
pub fn set_sync_folder(core: State<'_, Betterm>, path: String) -> Result<(), CoreError> {
    core.set_sync_folder(PathBuf::from(path))
}

/// Runs one sync pass against the sync folder of this device.
#[tauri::command]
pub async fn sync_now(core: State<'_, Betterm>) -> Result<SyncPassView, CoreError> {
    let pass = core.sync_now().await?;
    Ok(SyncPassView {
        records_pushed: pass.records.pushed,
        records_pulled: pass.records.pulled,
        records_refused: pass.records.refused.len(),
        records_pending: pass.records.pending.len(),
        header_selected: pass.header.selected.is_some(),
    })
}

/// Joins the vault from the sync folder with the recovery code, and sets a new master password. The records come with the
/// next sync pass.
#[tauri::command]
pub async fn join_from_sync_folder(
    core: State<'_, Betterm>,
    recovery_code: String,
    new_password: String,
) -> Result<(), CoreError> {
    core.join_from_sync_folder(
        SecretString::new(recovery_code),
        SecretString::new(new_password),
    )
    .await
}

/// Restores the vault from the sync folder with the recovery code, and sets a new master password. The records stay; the
/// password changes. A device that has no vault joins with `join_from_sync_folder` instead.
#[tauri::command]
pub async fn restore_from_sync_folder(
    core: State<'_, Betterm>,
    recovery_code: String,
    new_password: String,
) -> Result<(), CoreError> {
    core.restore_from_sync_folder(
        SecretString::new(recovery_code),
        SecretString::new(new_password),
    )
    .await
}
