use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use betterm_secret::SecretString;

use super::*;
use crate::error::ErrorCode;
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
fn a_session_only_verifier_trusts_the_confirmed_key_and_stores_nothing() {
    let scratch = Scratch::new("known-session-only");
    let slot = created(&scratch);
    let a = key(KEY_A);
    let verifier =
        ConnectVerifier::new_session_only(Arc::clone(&slot), Some(a.fingerprint().to_owned()));
    assert_eq!(verifier.verify(HOST, PORT, &a), HostKeyStatus::Trusted);
    assert_eq!(stored_count(&slot), 0);
    // A later connection that is not confirmed asks again, because nothing was kept.
    assert!(matches!(
        decide(&slot, HOST, PORT, &a, None),
        HostKeyStatus::Unknown { .. }
    ));
}

#[test]
fn a_session_only_verifier_still_refuses_a_changed_stored_key() {
    let scratch = Scratch::new("known-session-changed");
    let slot = created(&scratch);
    let a = key(KEY_A);
    let b = key(KEY_B);
    trust(&slot, &a);
    let verifier =
        ConnectVerifier::new_session_only(Arc::clone(&slot), Some(b.fingerprint().to_owned()));
    assert!(matches!(
        verifier.verify(HOST, PORT, &b),
        HostKeyStatus::Changed { .. }
    ));
    assert_eq!(stored_count(&slot), 1);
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

/// The views of the stored keys, read from the open vault.
fn views(slot: &VaultSlot) -> Vec<KnownHostView> {
    slot.with_open(|vault| manage::list(vault))
        .expect("the vault is open")
}

/// Stores `presented` for `HOST` as the user confirmed it, and returns its record id.
fn trust(slot: &VaultSlot, presented: &HostKey) -> uuid::Uuid {
    let confirmed = presented.fingerprint().to_owned();
    assert_eq!(
        decide(slot, HOST, PORT, presented, Some(&confirmed)),
        HostKeyStatus::Trusted
    );
    let current = views(slot)
        .into_iter()
        .find(|view| view.replaced_at.is_none() && view.fingerprint == presented.fingerprint())
        .expect("the confirmed key is stored");
    uuid::Uuid::parse_str(&current.id).expect("a record id is a UUID")
}

#[test]
fn a_reset_archives_the_key_and_the_next_connection_asks_again() {
    let scratch = Scratch::new("known-reset");
    let slot = created(&scratch);
    let a = key(KEY_A);
    let id = trust(&slot, &a);

    slot.with_open(|vault| manage::reset(vault, id))
        .expect("the reset succeeds");

    let after = views(&slot);
    assert_eq!(after.len(), 1, "the replaced key stays on record");
    assert!(after[0].replaced_at.is_some());
    assert_eq!(
        decide(&slot, HOST, PORT, &a, None),
        HostKeyStatus::Unknown {
            fingerprint: a.fingerprint().to_owned()
        },
        "the host asks for its key again"
    );

    // The new key is stored as a new record, and the replaced one stays beside it.
    trust(&slot, &key(KEY_B));
    let both = views(&slot);
    assert_eq!(both.len(), 2);
    assert_eq!(
        both.iter()
            .filter(|view| view.replaced_at.is_none())
            .count(),
        1
    );
}

#[test]
fn a_replaced_key_cannot_be_reset_again_and_an_unknown_id_is_not_found() {
    let scratch = Scratch::new("known-reset-twice");
    let slot = created(&scratch);
    let id = trust(&slot, &key(KEY_A));
    slot.with_open(|vault| manage::reset(vault, id))
        .expect("the first reset succeeds");

    let again = slot
        .with_open(|vault| manage::reset(vault, id))
        .expect_err("a replaced key is not current");
    assert_eq!(again.code(), ErrorCode::NotFound);
    let nothing = slot
        .with_open(|vault| manage::reset(vault, uuid::Uuid::nil()))
        .expect_err("no record has the nil id");
    assert_eq!(nothing.code(), ErrorCode::NotFound);
}

#[test]
fn removing_a_record_makes_the_next_connection_ask_again() {
    let scratch = Scratch::new("known-remove");
    let slot = created(&scratch);
    let a = key(KEY_A);
    let id = trust(&slot, &a);

    slot.with_open(|vault| manage::remove(vault, id))
        .expect("the record is removed");

    assert!(views(&slot).is_empty());
    assert_eq!(
        decide(&slot, HOST, PORT, &a, None),
        HostKeyStatus::Unknown {
            fingerprint: a.fingerprint().to_owned()
        }
    );
}
