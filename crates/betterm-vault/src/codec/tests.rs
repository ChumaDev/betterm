use betterm_secret::SecretBytes;
use betterm_secret::SecretString;

use super::*;
use crate::{ForwardKind, Setting};

fn host(auth: HostAuth) -> Host {
    Host {
        id: ItemId([3; ID_LEN]),
        name: "build box".to_owned(),
        group: Some(ItemId([4; ID_LEN])),
        hostname: "build.example.test".to_owned(),
        port: 2222,
        username: Some("deploy".to_owned()),
        tags: vec!["ci".to_owned(), "arm".to_owned()],
        auth,
    }
}

fn payload(item: Item, tombstone: bool) -> Payload {
    let item_id = item.id();
    let item_type = item.item_type();
    Payload {
        record_id: RecordId([7; ID_LEN]),
        item_id,
        item_type,
        parents: vec![RecordId([1; ID_LEN]), RecordId([2; ID_LEN])],
        revision: 5,
        body: if tombstone {
            Body::Tombstone
        } else {
            Body::Item(item)
        },
    }
}

fn known() -> KnownHost {
    KnownHost {
        id: ItemId([5; ID_LEN]),
        hostname: "git.example.test".to_owned(),
        port: 22,
        algorithm: "ssh-ed25519".to_owned(),
        public_key: vec![0, 0, 0, 11, 1, 2, 3],
        fingerprint: "SHA256:abc".to_owned(),
        first_seen: 1_700_000_000,
        last_verified: -1,
        replaced_at: None,
    }
}

/// A known host that a reset replaced, so its encoding carries the time.
fn replaced_known() -> KnownHost {
    KnownHost {
        replaced_at: Some(1_700_000_500),
        ..known()
    }
}

fn assert_host_eq(a: &Host, b: &Host) {
    assert_eq!(a.id, b.id);
    assert_eq!(a.name, b.name);
    assert_eq!(a.group, b.group);
    assert_eq!(a.hostname, b.hostname);
    assert_eq!(a.port, b.port);
    assert_eq!(a.username, b.username);
    assert_eq!(a.tags, b.tags);
    match (&a.auth, &b.auth) {
        (HostAuth::Prompt, HostAuth::Prompt) | (HostAuth::Agent, HostAuth::Agent) => {}
        (HostAuth::Password(x), HostAuth::Password(y)) => {
            assert_eq!(x.expose_secret(), y.expose_secret());
        }
        (HostAuth::Key(x), HostAuth::Key(y)) => assert_eq!(x, y),
        _ => panic!("auth kinds differ"),
    }
}

#[test]
fn host_round_trips_with_each_auth_kind() {
    let variants = [
        HostAuth::Prompt,
        HostAuth::Agent,
        HostAuth::Password(SecretString::new("pässwörd ✓".to_owned())),
        HostAuth::Key(ItemId([9; ID_LEN])),
    ];
    for auth in variants {
        let original = payload(Item::Host(host(auth)), false);
        let bytes = encode_payload(&original).expect("encode");
        let decoded = decode_payload(&bytes).expect("decode");
        assert_eq!(decoded.record_id, original.record_id);
        assert_eq!(decoded.item_id, original.item_id);
        assert_eq!(decoded.item_type, original.item_type);
        assert_eq!(decoded.parents, original.parents);
        assert_eq!(decoded.revision, original.revision);
        let (Body::Item(Item::Host(a)), Body::Item(Item::Host(b))) =
            (&original.body, &decoded.body)
        else {
            panic!("expected host bodies");
        };
        assert_host_eq(a, b);
    }
}

#[test]
fn known_host_round_trips_and_keeps_negative_times() {
    let original = payload(Item::KnownHost(known()), false);
    let bytes = encode_payload(&original).expect("encode");
    let decoded = decode_payload(&bytes).expect("decode");
    let Body::Item(Item::KnownHost(k)) = decoded.body else {
        panic!("expected a known host body");
    };
    assert_eq!(k, known());
}

#[test]
fn a_replaced_known_host_round_trips_with_its_time() {
    let original = payload(Item::KnownHost(replaced_known()), false);
    let bytes = encode_payload(&original).expect("encode");
    let decoded = decode_payload(&bytes).expect("decode");
    let Body::Item(Item::KnownHost(k)) = decoded.body else {
        panic!("expected a known host body");
    };
    assert_eq!(k, replaced_known());
    assert_eq!(k.replaced_at, Some(1_700_000_500));
}

#[test]
fn tombstone_round_trips_with_no_body_fields() {
    let original = payload(Item::KnownHost(known()), true);
    let bytes = encode_payload(&original).expect("encode");
    let decoded = decode_payload(&bytes).expect("decode");
    assert!(matches!(decoded.body, Body::Tombstone));
    assert_eq!(decoded.item_type, ItemType::KnownHost);
}

#[test]
fn item_types_outside_this_pass_are_not_implemented_for_encoding() {
    let setting = Item::Setting(Setting {
        id: ItemId([6; ID_LEN]),
        key: "theme".to_owned(),
        value: "dark".to_owned(),
    });
    assert_eq!(
        encode_payload(&payload(setting, false)).err(),
        Some(VaultError::NotImplemented)
    );
    let forward = Item::PortForward(crate::PortForward {
        id: ItemId([8; ID_LEN]),
        label: "db".to_owned(),
        host: ItemId([3; ID_LEN]),
        kind: ForwardKind::Local,
        bind_address: "127.0.0.1".to_owned(),
        bind_port: 5432,
        target_host: "db".to_owned(),
        target_port: 5432,
    });
    assert_eq!(
        encode_payload(&payload(forward, false)).err(),
        Some(VaultError::NotImplemented)
    );
}

#[test]
fn a_body_that_belongs_to_another_item_is_integrity() {
    let mut wrong = payload(Item::Host(host(HostAuth::Prompt)), false);
    wrong.item_id = ItemId([0xEE; ID_LEN]);
    assert_eq!(encode_payload(&wrong).err(), Some(VaultError::Integrity));
}

#[test]
fn decoding_rejects_truncation_trailing_bytes_and_unknown_tags() {
    let bytes = encode_payload(&payload(Item::Host(host(HostAuth::Agent)), false))
        .expect("encode")
        .to_vec();
    for cut in 0..bytes.len() {
        assert_eq!(
            decode_payload(&bytes[..cut]).err(),
            Some(VaultError::Format),
            "cut at {cut}"
        );
    }
    let mut trailing = bytes.clone();
    trailing.push(0);
    assert_eq!(decode_payload(&trailing).err(), Some(VaultError::Format));

    let mut unknown_type = bytes.clone();
    unknown_type[16] = 0xFF;
    assert_eq!(
        decode_payload(&unknown_type).err(),
        Some(VaultError::Format)
    );
}

#[test]
fn host_debug_prints_no_name_host_name_or_password() {
    let secret_host = host(HostAuth::Password(SecretString::new(
        "hunter2-do-not-print".to_owned(),
    )));
    let text = format!("{secret_host:?}");
    assert!(!text.contains("build box"));
    assert!(!text.contains("build.example.test"));
    assert!(!text.contains("hunter2"));
    assert!(text.contains("Password"));
}

fn group() -> Group {
    Group {
        id: ItemId([0x10; ID_LEN]),
        name: "lab ✓ group".to_owned(),
    }
}

fn ssh_key(passphrase: Option<&str>) -> SshKey {
    SshKey {
        id: ItemId([0x20; ID_LEN]),
        name: "build box key".to_owned(),
        pem: SecretBytes::new(b"-----BEGIN OPENSSH PRIVATE KEY-----\nAAAA\n".to_vec()),
        passphrase: passphrase.map(|text| SecretString::new(text.to_owned())),
    }
}

#[test]
fn group_round_trips_with_its_name() {
    let original = payload(Item::Group(group()), false);
    let bytes = encode_payload(&original).expect("encode");
    let decoded = decode_payload(&bytes).expect("decode");
    assert_eq!(decoded.item_type, ItemType::Group);
    let Body::Item(Item::Group(back)) = decoded.body else {
        panic!("expected a group body");
    };
    assert_eq!(back, group());
}

#[test]
fn ssh_key_round_trips_with_and_without_a_passphrase() {
    for passphrase in [None, Some("phrase ✓ test")] {
        let original = payload(Item::SshKey(ssh_key(passphrase)), false);
        let bytes = encode_payload(&original).expect("encode");
        let decoded = decode_payload(&bytes).expect("decode");
        assert_eq!(decoded.item_type, ItemType::SshKey);
        let Body::Item(Item::SshKey(back)) = decoded.body else {
            panic!("expected an ssh key body");
        };
        let want = ssh_key(passphrase);
        assert_eq!(back.id, want.id);
        assert_eq!(back.name, want.name);
        assert_eq!(back.pem.expose_secret(), want.pem.expose_secret());
        assert_eq!(
            back.passphrase.as_ref().map(SecretString::expose_secret),
            want.passphrase.as_ref().map(SecretString::expose_secret)
        );
    }
}

#[test]
fn group_and_ssh_key_payloads_reject_every_truncation() {
    for item in [Item::Group(group()), Item::SshKey(ssh_key(Some("p")))] {
        let bytes = encode_payload(&payload(item, false))
            .expect("encode")
            .to_vec();
        for cut in 0..bytes.len() {
            assert_eq!(
                decode_payload(&bytes[..cut]).err(),
                Some(VaultError::Format),
                "cut at {cut}"
            );
        }
    }
}

#[test]
fn an_unknown_passphrase_presence_tag_is_a_format_error() {
    // With no passphrase the presence tag is the last byte of the payload.
    let bytes = encode_payload(&payload(Item::SshKey(ssh_key(None)), false))
        .expect("encode")
        .to_vec();
    assert_eq!(bytes.last(), Some(&OPTIONAL_ABSENT));
    let mut bad = bytes.clone();
    *bad.last_mut().expect("a last byte") = 2;
    assert_eq!(decode_payload(&bad).err(), Some(VaultError::Format));
}

#[test]
fn an_unknown_auth_tag_is_a_format_error() {
    let bytes = encode_payload(&payload(Item::Host(host(HostAuth::Agent)), false))
        .expect("encode")
        .to_vec();
    // An Agent login has no field after its auth tag, so the tag is the last byte of the payload.
    let auth_tag_index = bytes.len() - 1;
    assert_eq!(bytes[auth_tag_index], AUTH_AGENT);
    let mut bad = bytes.clone();
    bad[auth_tag_index] = 9;
    assert_eq!(decode_payload(&bad).err(), Some(VaultError::Format));
}

#[test]
fn a_key_login_stores_only_the_key_id_and_no_key_bytes() {
    let key_id = ItemId([0x33; ID_LEN]);
    let bytes = encode_payload(&payload(Item::Host(host(HostAuth::Key(key_id))), false))
        .expect("encode")
        .to_vec();
    let tail = &bytes[bytes.len() - ID_LEN..];
    assert_eq!(tail, &key_id.0[..]);
    assert_eq!(bytes[bytes.len() - ID_LEN - 1], AUTH_KEY);
}
