//! Known hosts, held in memory: the host key each host and port was trusted with.
//!
//! A stored key is never overwritten. A different key for the same host and port is refused, and the refusal
//! stays until the store is rebuilt (the reset flow is not in this slice).

use core::fmt;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use betterm_ssh::{HostKey, HostKeyStatus, HostKeyVerifier};

/// The stored keys, keyed by lower-case host name and port.
#[derive(Default)]
pub(crate) struct KnownHosts {
    entries: Mutex<BTreeMap<(String, u16), HostKey>>,
}

impl fmt::Debug for KnownHosts {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Host names are not printed. The count is enough for a debug view.
        let count = self.entries.lock().map_or(0, |entries| entries.len());
        f.debug_struct("KnownHosts")
            .field("entries", &count)
            .finish_non_exhaustive()
    }
}

impl KnownHosts {
    /// Decides what to do with `presented` for `host` and `port`.
    ///
    /// A stored key equal to `presented` is trusted. A different stored key is `Changed`, and it stays stored. With
    /// no stored key, the key is stored and trusted only when `confirmed` equals its fingerprint, which is the
    /// fingerprint the user saw. Otherwise the answer is `Unknown` and nothing is stored. A poisoned lock refuses
    /// the key.
    pub(crate) fn decide(
        &self,
        host: &str,
        port: u16,
        presented: &HostKey,
        confirmed: Option<&str>,
    ) -> HostKeyStatus {
        let Ok(mut entries) = self.entries.lock() else {
            return HostKeyStatus::Reject;
        };
        let key = (host.to_ascii_lowercase(), port);
        match entries.get(&key) {
            Some(stored) if stored == presented => HostKeyStatus::Trusted,
            Some(stored) => HostKeyStatus::Changed {
                expected_fingerprint: stored.fingerprint().to_owned(),
            },
            None if confirmed == Some(presented.fingerprint()) => {
                entries.insert(key, presented.clone());
                HostKeyStatus::Trusted
            }
            None => HostKeyStatus::Unknown {
                fingerprint: presented.fingerprint().to_owned(),
            },
        }
    }
}

impl HostKeyVerifier for KnownHosts {
    /// Checks without storing anything. A key the user has not confirmed comes back as `Unknown`.
    fn verify(&self, host: &str, port: u16, presented: &HostKey) -> HostKeyStatus {
        self.decide(host, port, presented, None)
    }
}

/// The verifier for one connection. `confirmed` is the fingerprint the user saw in the last `host-key-unknown`
/// error. When it is set, an unknown key with that fingerprint is stored and trusted, and any other key is
/// refused as unknown. A trust decision therefore applies only to the key the user confirmed.
pub(crate) struct ConnectVerifier {
    known: Arc<KnownHosts>,
    confirmed: Option<String>,
}

impl ConnectVerifier {
    pub(crate) fn new(known: Arc<KnownHosts>, confirmed: Option<String>) -> Self {
        Self { known, confirmed }
    }
}

impl HostKeyVerifier for ConnectVerifier {
    fn verify(&self, host: &str, port: u16, presented: &HostKey) -> HostKeyStatus {
        self.known
            .decide(host, port, presented, self.confirmed.as_deref())
    }
}

#[cfg(test)]
mod tests {
    use base64::Engine;
    use base64::engine::general_purpose::STANDARD;

    use super::*;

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

    #[test]
    fn an_unknown_host_reports_the_fingerprint_and_stores_nothing() {
        let known = KnownHosts::default();
        let a = key(KEY_A);
        let status = known.verify(HOST, PORT, &a);
        assert_eq!(
            status,
            HostKeyStatus::Unknown {
                fingerprint: a.fingerprint().to_owned()
            }
        );
        assert!(matches!(
            known.verify(HOST, PORT, &a),
            HostKeyStatus::Unknown { .. }
        ));
    }

    #[test]
    fn a_confirmed_fingerprint_stores_the_key_and_later_checks_trust_it() {
        let known = KnownHosts::default();
        let a = key(KEY_A);
        let confirmed = a.fingerprint().to_owned();
        assert_eq!(
            known.decide(HOST, PORT, &a, Some(&confirmed)),
            HostKeyStatus::Trusted
        );
        assert_eq!(known.verify(HOST, PORT, &a), HostKeyStatus::Trusted);
    }

    #[test]
    fn a_confirmation_for_another_fingerprint_stores_nothing() {
        let known = KnownHosts::default();
        let a = key(KEY_A);
        let status = known.decide(HOST, PORT, &a, Some("SHA256:someone-else"));
        assert_eq!(
            status,
            HostKeyStatus::Unknown {
                fingerprint: a.fingerprint().to_owned()
            }
        );
        assert!(matches!(
            known.verify(HOST, PORT, &a),
            HostKeyStatus::Unknown { .. }
        ));
    }

    #[test]
    fn a_changed_key_is_refused_and_the_stored_key_is_never_overwritten() {
        let known = KnownHosts::default();
        let a = key(KEY_A);
        let b = key(KEY_B);
        known.decide(HOST, PORT, &a, Some(a.fingerprint()));

        let changed = HostKeyStatus::Changed {
            expected_fingerprint: a.fingerprint().to_owned(),
        };
        assert_eq!(known.verify(HOST, PORT, &b), changed);
        // Confirming the new key does not replace the stored one.
        assert_eq!(known.decide(HOST, PORT, &b, Some(b.fingerprint())), changed);
        assert_eq!(known.verify(HOST, PORT, &a), HostKeyStatus::Trusted);
    }

    #[test]
    fn host_and_port_are_separate_entries_and_host_names_ignore_case() {
        let known = KnownHosts::default();
        let a = key(KEY_A);
        known.decide("Unit.Invalid", PORT, &a, Some(a.fingerprint()));
        assert_eq!(
            known.verify("unit.invalid", PORT, &a),
            HostKeyStatus::Trusted
        );
        assert!(matches!(
            known.verify("unit.invalid", 22, &a),
            HostKeyStatus::Unknown { .. }
        ));
        assert!(matches!(
            known.verify("other.invalid", PORT, &a),
            HostKeyStatus::Unknown { .. }
        ));
    }

    #[test]
    fn a_connect_verifier_trusts_only_the_key_the_user_confirmed() {
        let known = Arc::new(KnownHosts::default());
        let a = key(KEY_A);
        let b = key(KEY_B);
        let verifier = ConnectVerifier::new(Arc::clone(&known), Some(a.fingerprint().to_owned()));
        assert_eq!(verifier.verify(HOST, PORT, &a), HostKeyStatus::Trusted);
        assert_eq!(known.verify(HOST, PORT, &a), HostKeyStatus::Trusted);

        let other_host = ConnectVerifier::new(Arc::clone(&known), Some(a.fingerprint().to_owned()));
        assert!(matches!(
            other_host.verify("elsewhere.invalid", PORT, &b),
            HostKeyStatus::Unknown { .. }
        ));
    }

    #[test]
    fn a_connect_verifier_without_confirmation_stores_nothing() {
        let known = Arc::new(KnownHosts::default());
        let a = key(KEY_A);
        let verifier = ConnectVerifier::new(Arc::clone(&known), None);
        assert!(matches!(
            verifier.verify(HOST, PORT, &a),
            HostKeyStatus::Unknown { .. }
        ));
        assert!(matches!(
            known.verify(HOST, PORT, &a),
            HostKeyStatus::Unknown { .. }
        ));
    }

    #[test]
    fn debug_output_shows_no_host_name() {
        let known = KnownHosts::default();
        let a = key(KEY_A);
        known.decide(HOST, PORT, &a, Some(a.fingerprint()));
        let rendered = format!("{known:?}");
        assert!(!rendered.contains("unit.invalid"));
        assert!(rendered.contains('1'));
    }
}
