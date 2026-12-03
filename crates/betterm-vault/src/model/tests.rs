use betterm_secret::{SecretBytes, SecretString};

use super::*;

#[test]
fn item_type_bytes_match_adr_0007_and_round_trip() {
    let expected = [
        (ItemType::Group, 1),
        (ItemType::Host, 2),
        (ItemType::Identity, 3),
        (ItemType::SshKey, 4),
        (ItemType::Snippet, 5),
        (ItemType::KnownHost, 6),
        (ItemType::PortForward, 7),
        (ItemType::Setting, 8),
    ];
    for (kind, byte) in expected {
        assert_eq!(kind.as_byte(), byte);
        assert_eq!(ItemType::from_byte(byte), Some(kind));
    }
}

#[test]
fn generated_item_ids_are_distinct() {
    let first = ItemId::generate().expect("generate");
    let second = ItemId::generate().expect("generate");
    assert_ne!(first, second);
    assert_eq!(first.0.len(), 16);
}

#[test]
fn unknown_item_type_bytes_are_rejected() {
    assert_eq!(ItemType::from_byte(0), None);
    assert_eq!(ItemType::from_byte(9), None);
    assert_eq!(ItemType::from_byte(u8::MAX), None);
}

#[test]
fn ssh_key_debug_shows_the_id_and_the_name_and_no_key_bytes() {
    let key = SshKey {
        id: ItemId([0xAB; 16]),
        name: "ops key".to_owned(),
        pem: SecretBytes::new(b"pem-sentinel-model".to_vec()),
        passphrase: Some(SecretString::new("phrase-sentinel-model".to_owned())),
    };
    let text = format!("{key:?}");
    assert!(text.contains("ops key"));
    assert!(text.contains("SshKey"));
    assert!(!text.contains("pem-sentinel"));
    assert!(!text.contains("phrase-sentinel"));
    assert!(
        !text.contains("[redacted]"),
        "the secret fields are not printed at all"
    );
}

#[test]
fn group_debug_shows_the_id_and_no_name() {
    let group = Group {
        id: ItemId([0xCD; 16]),
        name: "lab-secret-group".to_owned(),
    };
    let text = format!("{group:?}");
    assert!(text.contains("Group"));
    assert!(!text.contains("lab-secret-group"));
}

#[test]
fn a_key_auth_debug_shows_only_its_kind() {
    let text = format!("{:?}", HostAuth::Key(ItemId([0x11; 16])));
    assert_eq!(text, "Key");
}
