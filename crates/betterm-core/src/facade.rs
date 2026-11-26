use betterm_secret::SecretString;
use tokio::sync::broadcast;

use betterm_vault::{Host, ItemId};

use crate::{CoreError, SessionEvent, SessionId};

/// The API surface for the UI layer.
///
/// Methods take `&self`. Shared state, such as the open sessions and the
/// unlocked vault, arrives in M1 behind interior mutability.
#[derive(Debug, Default)]
pub struct Betterm {
    _private: (),
}

impl Betterm {
    /// Creates a facade with no vault unlocked and no sessions open.
    #[must_use]
    pub fn new() -> Self {
        Self { _private: () }
    }

    /// Unlocks the vault with the master password.
    ///
    /// # Errors
    ///
    /// Returns [`CoreError::NotImplemented`] until milestone M1.
    pub fn unlock_vault(&self, master_password: &SecretString) -> Result<(), CoreError> {
        // M1: not implemented.
        let _ = master_password;
        Err(CoreError::NotImplemented)
    }

    /// Locks the vault and drops the unlocked keys.
    ///
    /// # Errors
    ///
    /// Returns [`CoreError::NotImplemented`] until milestone M1.
    pub fn lock_vault(&self) -> Result<(), CoreError> {
        // M1: not implemented.
        Err(CoreError::NotImplemented)
    }

    /// Lists the hosts in the unlocked vault.
    ///
    /// # Errors
    ///
    /// Returns [`CoreError::VaultLocked`] when the vault is locked, or
    /// [`CoreError::NotImplemented`] until milestone M1.
    pub fn list_hosts(&self) -> Result<Vec<Host>, CoreError> {
        // M1: not implemented.
        Err(CoreError::NotImplemented)
    }

    /// Opens a terminal session to the host with id `host_id`.
    ///
    /// # Errors
    ///
    /// Returns [`CoreError::NotImplemented`] until milestone M1.
    pub fn open_session(&self, host_id: ItemId) -> Result<SessionId, CoreError> {
        // M1: not implemented.
        let _ = host_id;
        Err(CoreError::NotImplemented)
    }

    /// Writes input bytes to a session's PTY.
    ///
    /// # Errors
    ///
    /// Returns [`CoreError::NotImplemented`] until milestone M1.
    pub fn write_session(&self, session: SessionId, data: &[u8]) -> Result<(), CoreError> {
        // M1: not implemented.
        let _ = (session, data);
        Err(CoreError::NotImplemented)
    }

    /// Resizes a session's PTY.
    ///
    /// # Errors
    ///
    /// Returns [`CoreError::NotImplemented`] until milestone M1.
    pub fn resize_session(
        &self,
        session: SessionId,
        cols: u16,
        rows: u16,
    ) -> Result<(), CoreError> {
        // M1: not implemented.
        let _ = (session, cols, rows);
        Err(CoreError::NotImplemented)
    }

    /// Closes a session.
    ///
    /// # Errors
    ///
    /// Returns [`CoreError::NotImplemented`] until milestone M1.
    pub fn close_session(&self, session: SessionId) -> Result<(), CoreError> {
        // M1: not implemented.
        let _ = session;
        Err(CoreError::NotImplemented)
    }

    /// Subscribes to session events.
    ///
    /// # Errors
    ///
    /// Returns [`CoreError::NotImplemented`] until milestone M1.
    pub fn subscribe_events(&self) -> Result<broadcast::Receiver<SessionEvent>, CoreError> {
        // M1: not implemented.
        Err(CoreError::NotImplemented)
    }
}
