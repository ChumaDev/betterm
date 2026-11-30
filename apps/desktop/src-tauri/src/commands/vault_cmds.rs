//! The vault commands: status, lock, create, unlock and restore.

use betterm_core::{Betterm, CoreError, VaultStatus};
use tauri::State;

/// Whether the vault is absent, locked, or unlocked. It answers `"absent"`, `"locked"` or `"unlocked"`.
#[tauri::command]
pub fn vault_status(core: State<'_, Betterm>) -> VaultStatus {
    core.vault_status()
}

/// Closes the open shell and SFTP sessions, then the vault, and drops its keys (ADR 0011, ruling 3A).
#[tauri::command]
pub async fn lock_vault(core: State<'_, Betterm>) -> Result<(), CoreError> {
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

/// Creates the vault file with `password`, and leaves it unlocked. Returns the recovery code for the one display.
#[tauri::command]
pub fn create_vault(
    core: State<'_, Betterm>,
    password: String,
) -> Result<RecoveryCodeView, CoreError> {
    let code = core.create_vault(betterm_core::SecretString::new(password))?;
    Ok(RecoveryCodeView {
        code: code.expose_secret().to_owned(),
    })
}

/// Unlocks the vault with `password`.
#[tauri::command]
pub fn unlock_vault(core: State<'_, Betterm>, password: String) -> Result<(), CoreError> {
    core.unlock_vault(betterm_core::SecretString::new(password))
}

/// Restores access with the recovery code and sets a new password.
#[tauri::command]
pub fn restore_vault(
    core: State<'_, Betterm>,
    recovery_code: String,
    new_password: String,
) -> Result<(), CoreError> {
    core.restore_vault(
        betterm_core::SecretString::new(recovery_code),
        betterm_core::SecretString::new(new_password),
    )
}
