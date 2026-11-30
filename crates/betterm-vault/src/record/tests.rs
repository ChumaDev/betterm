//! Tests of the payload check against the envelope.

use betterm_sync::NONCE_LEN;

use super::*;

use super::*;

fn envelope() -> RecordEnvelope {
    RecordEnvelope {
        record_id: RecordId([1; 16]),
        revision: 3,
        parents: vec![RecordId([4; 16]), RecordId([5; 16])],
        key_epoch: 1,
        envelope_version: 1,
        nonce: [0; NONCE_LEN],
        ciphertext: Vec::new(),
    }
}

fn setting_payload() -> Payload {
    Payload {
        record_id: RecordId([1; 16]),
        item_id: ItemId([2; 16]),
        item_type: ItemType::Setting,
        parents: vec![RecordId([4; 16]), RecordId([5; 16])],
        revision: 3,
        body: Body::Item(Item::Setting(Setting {
            id: ItemId([2; 16]),
            key: "theme".to_owned(),
            value: "dark".to_owned(),
        })),
    }
}

#[test]
fn matching_payload_passes() {
    assert_eq!(setting_payload().check_against(&envelope()), Ok(()));
}

#[test]
fn each_repeated_envelope_field_must_equal_the_payload() {
    let mut env = envelope();
    env.record_id = RecordId([9; 16]);
    assert_eq!(
        setting_payload().check_against(&env),
        Err(VaultError::Integrity)
    );

    let mut env = envelope();
    env.parents.pop();
    assert_eq!(
        setting_payload().check_against(&env),
        Err(VaultError::Integrity)
    );
}

#[test]
fn envelope_epoch_and_version_do_not_affect_the_payload_check() {
    let mut env = envelope();
    env.key_epoch = 7;
    env.envelope_version = 9;
    assert_eq!(setting_payload().check_against(&env), Ok(()));
}

#[test]
fn body_type_must_match_the_payload_item_type() {
    let mut payload = setting_payload();
    payload.item_type = ItemType::Host;
    assert_eq!(
        payload.check_against(&envelope()),
        Err(VaultError::Integrity)
    );
}

#[test]
fn body_item_must_belong_to_the_payload_item() {
    let mut payload = setting_payload();
    payload.item_id = ItemId([7; 16]);
    assert_eq!(
        payload.check_against(&envelope()),
        Err(VaultError::Integrity)
    );
}

#[test]
fn tombstone_checks_only_the_repeated_fields() {
    let payload = Payload {
        body: Body::Tombstone,
        ..setting_payload()
    };
    assert_eq!(payload.check_against(&envelope()), Ok(()));
    let mut env = envelope();
    env.parents.pop();
    assert_eq!(payload.check_against(&env), Err(VaultError::Integrity));
}

#[test]
fn the_payload_revision_copy_is_not_checked() {
    // The envelope revision is under the AEAD associated data. No decision reads a revision number (CLAUDE.md rule 12).
    let mut env = envelope();
    env.revision = 2;
    assert_eq!(setting_payload().check_against(&env), Ok(()));
}
