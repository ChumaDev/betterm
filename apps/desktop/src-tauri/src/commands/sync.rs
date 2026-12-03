//! The sync commands: the sync folder of this device, one sync pass, and joining the vault from the folder. Each one is a thin
//! wrapper over betterm-core. The folder path is local state and is never logged.

use std::path::PathBuf;

use betterm_core::{Betterm, CoreError, SecretString};
use tauri::{AppHandle, Runtime, State};

use crate::sync_loop::SyncLoop;
use crate::sync_view::{SyncPassView, SyncStatusView};

/// The sync folder of this device, or `None` when none is set.
#[tauri::command]
pub fn get_sync_folder(core: State<'_, Betterm>) -> Result<Option<String>, CoreError> {
    Ok(core
        .sync_folder()?
        .map(|path| path.to_string_lossy().into_owned()))
}

/// The outcome of the last automatic sync pass, or `null` when none has run since the app started.
#[tauri::command]
pub fn get_sync_status(sync: State<'_, SyncLoop>) -> Option<SyncStatusView> {
    sync.last_status()
}

/// Sets the sync folder of this device. The folder need not be reachable now. When the vault is open, the automatic loop
/// restarts on the new folder, and its first pass runs at once.
#[tauri::command]
pub fn set_sync_folder<R: Runtime>(
    app: AppHandle<R>,
    core: State<'_, Betterm>,
    sync: State<'_, SyncLoop>,
    path: String,
) -> Result<(), CoreError> {
    core.set_sync_folder(PathBuf::from(path))?;
    sync.restart(&app);
    Ok(())
}

/// Runs one sync pass against the sync folder of this device.
#[tauri::command]
pub async fn sync_now(core: State<'_, Betterm>) -> Result<SyncPassView, CoreError> {
    let pass = core.sync_now().await?;
    Ok(SyncPassView::of(&pass))
}

/// Joins the vault from the sync folder with the recovery code, and sets a new master password. The records come with the
/// next sync pass.
#[tauri::command]
pub async fn join_from_sync_folder<R: Runtime>(
    app: AppHandle<R>,
    core: State<'_, Betterm>,
    sync: State<'_, SyncLoop>,
    recovery_code: String,
    new_password: String,
) -> Result<(), CoreError> {
    core.join_from_sync_folder(
        SecretString::new(recovery_code),
        SecretString::new(new_password),
    )
    .await?;
    sync.restart(&app);
    Ok(())
}

/// Restores the vault from the sync folder with the recovery code, and sets a new master password. The records stay; the
/// password changes. A device that has no vault joins with `join_from_sync_folder` instead.
#[tauri::command]
pub async fn restore_from_sync_folder<R: Runtime>(
    app: AppHandle<R>,
    core: State<'_, Betterm>,
    sync: State<'_, SyncLoop>,
    recovery_code: String,
    new_password: String,
) -> Result<(), CoreError> {
    core.restore_from_sync_folder(
        SecretString::new(recovery_code),
        SecretString::new(new_password),
    )
    .await?;
    sync.restart(&app);
    Ok(())
}
