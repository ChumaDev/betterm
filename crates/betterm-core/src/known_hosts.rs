//! Known host keys, held in the vault (ADR 0002, ADR 0006). The key of each host and port is stored when the user
//! confirms it.
//!
//! A stored key is never overwritten. A different key for the same host and port is `Changed`, and it blocks. While
//! the vault is locked, or when a read or a write fails, the key is rejected, so the connection stops.

use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use betterm_ssh::{HostKey, HostKeyStatus, HostKeyVerifier};
use betterm_vault::{ItemId, KnownHost, Vault};

use crate::error::CoreError;
use crate::vault::VaultSlot;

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
    let stored = open
        .known_hosts()?
        .into_iter()
        .find(|known| known.port == port && known.hostname.eq_ignore_ascii_case(host));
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

#[cfg(test)]
mod tests {
    use base64::Engine;
    use base64::engine::general_purpose::STANDARD;
    use betterm_secret::SecretString;

    use super::*;
    use crate::ssh_import::tests::Scratch;
    use crate::vault::{VaultStatus, test_kdf};

    /// The wire blob of an ed25519 public key line. Only the public half appears here.
    fn key(line: &str) -> HostKey {
        let blob_text = line
            .split_whitespace()
            .nth(1)
            .expect("a key line has a blob");
        let blob = STANDARD.decode(blob_text).expect("the blob is base64");
        HostKey::from_wire("ssh-ed25519", &blob).expect("a valid ed25519 key")
    }

    /// A public key made for these tests. Its private half was discarded.
    const KEY_A: &str =
        "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIDhVMjZGhlXoIZTFmBbwObjbsoDW4Fm/UHTEkFppNQbZ";
    /// A second public key made for these tests. Its private half was discarded.
    const KEY_B: &str =
        "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIJrtoZycZaWt39HLEJ65TQnhuodtymO9pBLi/b/X1UEH";
    const HOST: &str = "unit.invalid";
    const PORT: u16 = 2222;
    const PASSWORD: &str = "known-host-test-password";

    /// A vault slot in a fresh folder, created and open.
    fn created(scratch: &Scratch) -> Arc<VaultSlot> {
        let slot = Arc::new(VaultSlot::new(
            Some(scratch.path().join("vault.betterm")),
            test_kdf(),
        ));
        slot.create(SecretString::new(PASSWORD.to_owned()))
            .expect("the vault is created");
        slot
    }

    /// The number of known hosts stored in the open vault.
    fn stored_count(slot: &VaultSlot) -> usize {
        slot.with_open(|vault| Ok(vault.known_hosts()?.len()))
            .expect("the vault is open")
    }

    #[test]
    fn an_unknown_host_reports_the_fingerprint_and_stores_nothing() {
        let scratch = Scratch::new("known-unknown");
        let slot = created(&scratch);
        let a = key(KEY_A);
        assert_eq!(
            decide(&slot, HOST, PORT, &a, None),
            HostKeyStatus::Unknown {
                fingerprint: a.fingerprint().to_owned()
            }
        );
        assert_eq!(stored_count(&slot), 0);
    }

    #[test]
    fn a_confirmed_fingerprint_stores_the_key_and_later_checks_trust_it() {
        let scratch = Scratch::new("known-confirm");
        let slot = created(&scratch);
        let a = key(KEY_A);
        let confirmed = a.fingerprint().to_owned();
        assert_eq!(
            decide(&slot, HOST, PORT, &a, Some(&confirmed)),
            HostKeyStatus::Trusted
        );
        assert_eq!(stored_count(&slot), 1);
        assert_eq!(decide(&slot, HOST, PORT, &a, None), HostKeyStatus::Trusted);
    }

    #[test]
    fn a_confirmation_for_another_fingerprint_stores_nothing() {
        let scratch = Scratch::new("known-other");
        let slot = created(&scratch);
        let a = key(KEY_A);
        assert_eq!(
            decide(&slot, HOST, PORT, &a, Some("SHA256:someone-else")),
            HostKeyStatus::Unknown {
                fingerprint: a.fingerprint().to_owned()
            }
        );
        assert_eq!(stored_count(&slot), 0);
    }

    #[test]
    fn a_changed_key_is_refused_and_the_stored_key_is_never_overwritten() {
        let scratch = Scratch::new("known-changed");
        let slot = created(&scratch);
        let a = key(KEY_A);
        let b = key(KEY_B);
        decide(&slot, HOST, PORT, &a, Some(a.fingerprint()));

        let changed = HostKeyStatus::Changed {
            expected_fingerprint: a.fingerprint().to_owned(),
        };
        assert_eq!(decide(&slot, HOST, PORT, &b, None), changed);
        // Confirming the new key does not replace the stored one.
        assert_eq!(
            decide(&slot, HOST, PORT, &b, Some(b.fingerprint())),
            changed
        );
        assert_eq!(decide(&slot, HOST, PORT, &a, None), HostKeyStatus::Trusted);
        assert_eq!(stored_count(&slot), 1);
    }

    #[test]
    fn host_and_port_are_separate_entries_and_host_names_ignore_case() {
        let scratch = Scratch::new("known-keys");
        let slot = created(&scratch);
        let a = key(KEY_A);
        decide(&slot, "Unit.Invalid", PORT, &a, Some(a.fingerprint()));
        assert_eq!(
            decide(&slot, "unit.invalid", PORT, &a, None),
            HostKeyStatus::Trusted
        );
        assert!(matches!(
            decide(&slot, "unit.invalid", 22, &a, None),
            HostKeyStatus::Unknown { .. }
        ));
        assert!(matches!(
            decide(&slot, "other.invalid", PORT, &a, None),
            HostKeyStatus::Unknown { .. }
        ));
    }

    #[test]
    fn a_connect_verifier_trusts_only_the_key_the_user_confirmed() {
        let scratch = Scratch::new("known-verifier");
        let slot = created(&scratch);
        let a = key(KEY_A);
        let b = key(KEY_B);
        let verifier = ConnectVerifier::new(Arc::clone(&slot), Some(a.fingerprint().to_owned()));
        assert_eq!(verifier.verify(HOST, PORT, &a), HostKeyStatus::Trusted);
        assert_eq!(decide(&slot, HOST, PORT, &a, None), HostKeyStatus::Trusted);

        let other_host = ConnectVerifier::new(Arc::clone(&slot), Some(a.fingerprint().to_owned()));
        assert!(matches!(
            other_host.verify("elsewhere.invalid", PORT, &b),
            HostKeyStatus::Unknown { .. }
        ));
    }

    #[test]
    fn a_connect_verifier_without_confirmation_stores_nothing() {
        let scratch = Scratch::new("known-no-confirm");
        let slot = created(&scratch);
        let a = key(KEY_A);
        let verifier = ConnectVerifier::new(Arc::clone(&slot), None);
        assert!(matches!(
            verifier.verify(HOST, PORT, &a),
            HostKeyStatus::Unknown { .. }
        ));
        assert_eq!(stored_count(&slot), 0);
    }

    #[test]
    fn a_trusted_key_survives_a_restart_of_the_vault() {
        let scratch = Scratch::new("known-restart");
        let path = scratch.path().join("vault.betterm");
        let a = key(KEY_A);
        {
            let slot = created(&scratch);
            decide(&slot, HOST, PORT, &a, Some(a.fingerprint()));
        }
        let reopened = VaultSlot::new(Some(path), test_kdf());
        assert_eq!(reopened.status(), VaultStatus::Locked);
        reopened
            .unlock(SecretString::new(PASSWORD.to_owned()))
            .expect("the password opens the vault");
        assert_eq!(
            decide(&reopened, HOST, PORT, &a, None),
            HostKeyStatus::Trusted
        );
    }

    #[test]
    fn a_locked_vault_rejects_every_key() {
        let scratch = Scratch::new("known-locked");
        let slot = created(&scratch);
        let a = key(KEY_A);
        slot.lock();
        assert_eq!(
            decide(&slot, HOST, PORT, &a, Some(a.fingerprint())),
            HostKeyStatus::Reject
        );
        assert_eq!(decide(&slot, HOST, PORT, &a, None), HostKeyStatus::Reject);
    }
}
