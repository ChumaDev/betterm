//! The vault commands: status, lock, create, unlock and restore.

use betterm_core::{Betterm, CoreError, VaultStatus};
use tauri::{AppHandle, Runtime, State};

use crate::sync_loop::SyncLoop;

/// Whether the vault is absent, locked, or unlocked. It answers `"absent"`, `"locked"` or `"unlocked"`.
#[tauri::command]
pub fn vault_status(core: State<'_, Betterm>) -> VaultStatus {
    core.vault_status()
}

/// Stops the sync loop, then closes the open shell and SFTP sessions and the vault, and drops its keys (ADR 0011, ruling 3A).
/// The loop stops first, so no pass runs against the locked vault.
#[tauri::command]
pub async fn lock_vault(
    core: State<'_, Betterm>,
    sync: State<'_, SyncLoop>,
) -> Result<(), CoreError> {
    sync.stop();
    core.lock_closing_sessions().await;
    Ok(())
}

/// The recovery code shown once after a vault is created. The shell keeps no copy of it.
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecoveryCodeView {
    /// The code text, grouped in fours. Shown once; never logged or stored.
    pub code: String,
}

/// Creates the vault file with `password`, and leaves it unlocked. Returns the recovery code for the one display. The sync
/// loop starts if a folder is set, which a new vault does not have yet.
#[tauri::command]
pub fn create_vault<R: Runtime>(
    app: AppHandle<R>,
    core: State<'_, Betterm>,
    sync: State<'_, SyncLoop>,
    password: String,
) -> Result<RecoveryCodeView, CoreError> {
    let code = core.create_vault(betterm_core::SecretString::new(password))?;
    sync.restart(&app);
    Ok(RecoveryCodeView {
        code: code.expose_secret().to_owned(),
    })
}

/// Unlocks the vault with `password`. The sync loop starts if a folder is set.
#[tauri::command]
pub fn unlock_vault<R: Runtime>(
    app: AppHandle<R>,
    core: State<'_, Betterm>,
    sync: State<'_, SyncLoop>,
    password: String,
) -> Result<(), CoreError> {
    core.unlock_vault(betterm_core::SecretString::new(password))?;
    sync.restart(&app);
    Ok(())
}

/// Restores access with the recovery code and sets a new password. The sync loop starts if a folder is set.
#[tauri::command]
pub fn restore_vault<R: Runtime>(
    app: AppHandle<R>,
    core: State<'_, Betterm>,
    sync: State<'_, SyncLoop>,
    recovery_code: String,
    new_password: String,
) -> Result<(), CoreError> {
    core.restore_vault(
        betterm_core::SecretString::new(recovery_code),
        betterm_core::SecretString::new(new_password),
    )?;
    sync.restart(&app);
    Ok(())
}
