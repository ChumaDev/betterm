//! Known host keys, held in the vault (ADR 0002, ADR 0006). The key of each host and port is stored when the user
//! confirms it. A reset archives the key, so the connection asks again, and the archived key stays as history (DESIGN
//! 5.13). The list and the actions of the Known hosts screen are in `manage`.
//!
//! A stored key is never overwritten. A different key for the same host and port is `Changed`, and it blocks. While
//! the vault is locked, or when a read or a write fails, the key is rejected, so the connection stops.

use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use betterm_ssh::{HostKey, HostKeyStatus, HostKeyVerifier};
use betterm_vault::{ItemId, KnownHost, Vault};

use crate::error::CoreError;
use crate::vault::VaultSlot;

pub(crate) mod manage;

pub use manage::KnownHostView;

#[cfg(test)]
mod tests;

/// Where a key that the user confirms is kept.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Keep {
    /// The vault stores the key as a known host, so later connections trust it.
    Vault,
    /// Nothing is stored. The key is trusted for the connection that the confirmation belongs to, and no later one.
    SessionOnly,
}

/// Decides as [`decide_keeping`] does with [`Keep::Vault`]: a confirmed key is stored as a known host. The connection
/// path uses `decide_keeping` directly, so this wrapper is for the tests only.
///
/// A stored key with the same algorithm and bytes is trusted. A different stored key is `Changed`, and nothing is
/// stored. With no stored key, the key is stored and trusted only when `confirmed` equals its fingerprint, which is
/// the fingerprint the user saw. Otherwise the answer is `Unknown` and nothing is stored. A locked vault, and a
/// failed read or write, reject the key.
#[cfg(test)]
pub(crate) fn decide(
    vault: &VaultSlot,
    host: &str,
    port: u16,
    presented: &HostKey,
    confirmed: Option<&str>,
) -> HostKeyStatus {
    decide_keeping(vault, host, port, presented, confirmed, Keep::Vault)
}

/// The decision of [`decide`], with a confirmed key kept as `keep` says. A stored key decides the same way for both.
pub(crate) fn decide_keeping(
    vault: &VaultSlot,
    host: &str,
    port: u16,
    presented: &HostKey,
    confirmed: Option<&str>,
    keep: Keep,
) -> HostKeyStatus {
    vault
        .with_open(|open| decide_in(open, host, port, presented, confirmed, keep))
        .unwrap_or(HostKeyStatus::Reject)
}

/// The decision of [`decide_keeping`], on an open vault.
fn decide_in(
    open: &mut Vault,
    host: &str,
    port: u16,
    presented: &HostKey,
    confirmed: Option<&str>,
    keep: Keep,
) -> Result<HostKeyStatus, CoreError> {
    let stored = open.known_hosts()?.into_iter().find(|known| {
        known.replaced_at.is_none()
            && known.port == port
            && known.hostname.eq_ignore_ascii_case(host)
    });
    match stored {
        Some(known)
            if known.algorithm == presented.algorithm()
                && known.public_key.as_slice() == presented.public_key() =>
        {
            Ok(HostKeyStatus::Trusted)
        }
        Some(known) => Ok(HostKeyStatus::Changed {
            expected_fingerprint: known.fingerprint,
        }),
        None if confirmed == Some(presented.fingerprint()) => {
            if keep == Keep::Vault {
                open.put_known_host(new_known_host(host, port, presented)?)?;
            }
            Ok(HostKeyStatus::Trusted)
        }
        None => Ok(HostKeyStatus::Unknown {
            fingerprint: presented.fingerprint().to_owned(),
        }),
    }
}

/// The record of a key that the user has just trusted. The first and last times are now, and the host name is
/// stored in lower case. A later match does not write a record, so `last_verified` keeps this first time. A write
/// per connect would append a record to the vault file each time, and the file keeps every record.
fn new_known_host(host: &str, port: u16, presented: &HostKey) -> Result<KnownHost, CoreError> {
    let now = unix_now();
    Ok(KnownHost {
        id: ItemId::generate()?,
        hostname: host.to_ascii_lowercase(),
        port,
        algorithm: presented.algorithm().to_owned(),
        public_key: presented.public_key().to_vec(),
        fingerprint: presented.fingerprint().to_owned(),
        first_seen: now,
        last_verified: now,
        replaced_at: None,
    })
}

/// Seconds since the Unix epoch. A clock before the epoch reads as zero.
fn unix_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|elapsed| i64::try_from(elapsed.as_secs()).ok())
        .unwrap_or(0)
}

/// The verifier for one connection. `confirmed` is the fingerprint the user saw in the last `host-key-unknown`
/// error. When it is set, an unknown key with that fingerprint is trusted, and any other key is refused as unknown.
/// A trust decision therefore applies only to the key the user confirmed. The trusted key is stored as a known host,
/// unless the verifier is session-only.
pub(crate) struct ConnectVerifier {
    vault: Arc<VaultSlot>,
    confirmed: Option<String>,
    keep: Keep,
}

impl ConnectVerifier {
    /// A verifier whose confirmed key is stored as a known host.
    pub(crate) fn new(vault: Arc<VaultSlot>, confirmed: Option<String>) -> Self {
        Self {
            vault,
            confirmed,
            keep: Keep::Vault,
        }
    }

    /// A verifier for a staged Quick connect target. A confirmed key is trusted for this connection, and nothing is
    /// stored.
    pub(crate) fn new_session_only(vault: Arc<VaultSlot>, confirmed: Option<String>) -> Self {
        Self {
            vault,
            confirmed,
            keep: Keep::SessionOnly,
        }
    }
}

impl HostKeyVerifier for ConnectVerifier {
    fn verify(&self, host: &str, port: u16, presented: &HostKey) -> HostKeyStatus {
        decide_keeping(
            &self.vault,
            host,
            port,
            presented,
            self.confirmed.as_deref(),
            self.keep,
        )
    }
}
