//! The Known hosts commands of the facade (DESIGN 5.13): list the stored keys, reset one, and remove one.

use crate::error::CoreError;
use crate::known_hosts::KnownHostView;
use crate::known_hosts::manage;

use super::{Betterm, parse_id};

impl Betterm {
    /// Lists the stored keys, the current ones and the replaced ones. The list is empty while the vault is locked or
    /// absent, like the host list.
    #[must_use]
    pub fn list_known_hosts(&self) -> Vec<KnownHostView> {
        self.vault
            .with_open(|vault| manage::list(vault))
            .unwrap_or_default()
    }

    /// Resets the key of the record `id`. The key is archived, and the next connection to its host asks for the key
    /// again, so the user confirms the new key on that connection (DESIGN 5.8, step 3).
    ///
    /// # Errors
    ///
    /// Returns `vault-locked` or `vault-absent` when the vault is not open, and `not-found` for an id that names no
    /// current key, including a key that is already replaced.
    pub fn reset_known_host(&self, id: &str) -> Result<(), CoreError> {
        let id = parse_id(id)?;
        self.vault.with_open(|vault| manage::reset(vault, id))
    }

    /// Removes the record `id`, a current key or a replaced one.
    ///
    /// # Errors
    ///
    /// Returns `vault-locked` or `vault-absent` when the vault is not open, and `not-found` for an id that names no
    /// record.
    pub fn remove_known_host(&self, id: &str) -> Result<(), CoreError> {
        let id = parse_id(id)?;
        self.vault.with_open(|vault| manage::remove(vault, id))
    }
}
