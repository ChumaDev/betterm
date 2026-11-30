//! Tests of the vault slot: its absent state and its status contract strings.

use super::*;

#[test]
fn a_slot_without_a_path_is_absent_and_has_no_vault() {
    let slot = VaultSlot::new(None, test_kdf());
    assert_eq!(slot.status(), VaultStatus::Absent);
    let error = slot.with_open(|_| Ok(())).expect_err("nothing is open");
    assert_eq!(error.code(), ErrorCode::VaultAbsent);
    let error = slot
        .unlock(SecretString::new("pw".to_owned()))
        .expect_err("no file");
    assert_eq!(error.code(), ErrorCode::VaultAbsent);
}

#[test]
fn the_status_serializes_as_its_contract_string() {
    assert_eq!(
        serde_json::to_value(VaultStatus::Absent).expect("serializes"),
        serde_json::json!("absent")
    );
    assert_eq!(
        serde_json::to_value(VaultStatus::Locked).expect("serializes"),
        serde_json::json!("locked")
    );
    assert_eq!(
        serde_json::to_value(VaultStatus::Unlocked).expect("serializes"),
        serde_json::json!("unlocked")
    );
}
