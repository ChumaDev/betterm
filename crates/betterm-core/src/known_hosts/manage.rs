//! The Known hosts screen of the core (DESIGN 5.13): the list of stored keys with their replaced keys, a reset that
//! archives the current key, and a remove that deletes a record.

use core::fmt;

use betterm_vault::{ItemId, Vault};
use serde::Serialize;
use uuid::Uuid;

use crate::error::CoreError;

use super::unix_now;

/// One stored key, as the Known hosts screen shows it. The public key is not shown, only its fingerprint, and the
/// view holds no secret. It serializes with camelCase keys.
///
/// `Debug` names the id and whether the key is the current one. It omits the host name.
#[derive(Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KnownHostView {
    /// The record id, as a UUID string.
    pub id: String,
    /// The host name, in lower case as it was stored.
    pub hostname: String,
    /// The TCP port.
    pub port: u16,
    /// The key algorithm, for example `ssh-ed25519`.
    pub algorithm: String,
    /// The SHA-256 fingerprint in the OpenSSH form.
    pub fingerprint: String,
    /// Unix seconds when the key was first trusted.
    pub first_verified: i64,
    /// Unix seconds when the key last matched a connection.
    pub last_used: i64,
    /// Unix seconds when a reset replaced the key, or `None` for the key the host presents now.
    pub replaced_at: Option<i64>,
}

impl fmt::Debug for KnownHostView {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("KnownHostView")
            .field("id", &self.id)
            .field("current", &self.replaced_at.is_none())
            .finish_non_exhaustive()
    }
}

/// The stored keys, the current ones and the replaced ones, sorted by host, port and the time they were first
/// trusted. A replaced key sits in the same list as the current one, so the history reads in order.
///
/// # Errors
///
/// Returns the code of the vault failure when the records cannot be read.
pub(crate) fn list(vault: &Vault) -> Result<Vec<KnownHostView>, CoreError> {
    let mut known = vault.known_hosts()?;
    known.sort_by(|a, b| {
        (a.hostname.as_str(), a.port, a.first_seen).cmp(&(
            b.hostname.as_str(),
            b.port,
            b.first_seen,
        ))
    });
    Ok(known
        .into_iter()
        .map(|known| KnownHostView {
            id: Uuid::from_bytes(known.id.0).to_string(),
            hostname: known.hostname,
            port: known.port,
            algorithm: known.algorithm,
            fingerprint: known.fingerprint,
            first_verified: known.first_seen,
            last_used: known.last_verified,
            replaced_at: known.replaced_at,
        })
        .collect())
}

/// Archives the current key of the record `id`, so that the next connection to its host asks for the key again. The
/// archived key stays in the vault as history.
///
/// # Errors
///
/// Returns `not-found` when no current key has that id, which includes a key that is already replaced. Nothing is
/// written on error.
pub(crate) fn reset(vault: &mut Vault, id: Uuid) -> Result<(), CoreError> {
    vault.archive_known_host(ItemId(id.into_bytes()), unix_now())?;
    Ok(())
}

/// Deletes the record `id`, current or replaced. Deleting the current key makes the next connection to its host ask for
/// trust again. Deleting a replaced key changes nothing a connection sees, since only the current key matches.
///
/// # Errors
///
/// Returns `not-found` when no record has that id.
pub(crate) fn remove(vault: &mut Vault, id: Uuid) -> Result<(), CoreError> {
    vault.remove_known_host(ItemId(id.into_bytes()))?;
    Ok(())
}
