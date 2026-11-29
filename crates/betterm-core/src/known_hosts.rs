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

/// Decides what to do with `presented` for `host` and `port`, and stores a confirmed key in the vault.
///
/// A stored key with the same algorithm and bytes is trusted. A different stored key is `Changed`, and nothing is
/// stored. With no stored key, the key is stored and trusted only when `confirmed` equals its fingerprint, which is
/// the fingerprint the user saw. Otherwise the answer is `Unknown` and nothing is stored. A locked vault, and a
/// failed read or write, reject the key.
pub(crate) fn decide(
    vault: &VaultSlot,
    host: &str,
    port: u16,
    presented: &HostKey,
    confirmed: Option<&str>,
) -> HostKeyStatus {
    vault
        .with_open(|open| decide_in(open, host, port, presented, confirmed))
        .unwrap_or(HostKeyStatus::Reject)
}

/// The decision of [`decide`], on an open vault.
fn decide_in(
    open: &mut Vault,
    host: &str,
    port: u16,
    presented: &HostKey,
    confirmed: Option<&str>,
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
            open.put_known_host(new_known_host(host, port, presented)?)?;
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
/// error. When it is set, an unknown key with that fingerprint is stored and trusted, and any other key is refused
/// as unknown. A trust decision therefore applies only to the key the user confirmed.
pub(crate) struct ConnectVerifier {
    vault: Arc<VaultSlot>,
    confirmed: Option<String>,
}

impl ConnectVerifier {
    pub(crate) fn new(vault: Arc<VaultSlot>, confirmed: Option<String>) -> Self {
        Self { vault, confirmed }
    }
}

impl HostKeyVerifier for ConnectVerifier {
    fn verify(&self, host: &str, port: u16, presented: &HostKey) -> HostKeyStatus {
        decide(
            &self.vault,
            host,
            port,
            presented,
            self.confirmed.as_deref(),
        )
    }
}
