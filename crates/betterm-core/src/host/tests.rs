use serde_json::json;

use super::*;
use std::collections::HashMap;

use betterm_secret::{SecretBytes, SecretString};
use betterm_vault::{Host as VaultHost, HostAuth as VaultAuth, ItemId};
use uuid::Uuid;

use crate::error::ErrorCode;

const SECRET_PASSWORD: &str = "pw-sentinel-7f3a";
const HOSTNAME: &str = "db.internal.test";
const USERNAME: &str = "operator-sentinel";

fn password_input() -> HostInput {
    HostInput {
        name: "Build box".to_owned(),
        group: None,
        hostname: HOSTNAME.to_owned(),
        port: 22,
        username: USERNAME.to_owned(),
        tags: vec!["ci".to_owned()],
        auth: Some(HostAuth::Password(SecretString::new(
            SECRET_PASSWORD.to_owned(),
        ))),
    }
}

fn key_input() -> HostInput {
    HostInput {
        name: "Key box".to_owned(),
        group: None,
        hostname: "key.internal.test".to_owned(),
        port: 2200,
        username: "keyuser".to_owned(),
        tags: vec![],
        auth: Some(HostAuth::Key {
            key_pem: SecretBytes::new(b"not-a-real-key-test-only".to_vec()),
            passphrase: None,
        }),
    }
}

#[test]
fn invalid_input_is_refused_before_any_conversion() {
    let cases: Vec<fn(&mut HostInput)> = vec![
        |input| input.name = "   ".to_owned(),
        |input| input.hostname = String::new(),
        |input| input.hostname = "two words".to_owned(),
        |input| input.username.clear(),
        |input| input.port = 0,
        |input| input.group = Some("  ".to_owned()),
    ];
    for mutate in cases {
        let mut input = password_input();
        mutate(&mut input);
        let error = input.validate().expect_err("invalid input is refused");
        assert_eq!(error.code(), ErrorCode::InvalidInput);
        assert_eq!(error.detail(), None);
    }
}

#[test]
fn an_empty_key_is_refused() {
    let mut input = key_input();
    input.auth = Some(HostAuth::Key {
        key_pem: SecretBytes::new(Vec::new()),
        passphrase: None,
    });
    let error = input.validate().expect_err("an empty key is refused");
    assert_eq!(error.code(), ErrorCode::InvalidInput);
}

/// The host record of an input that converts, with no group id resolved yet.
fn record_of(id: Uuid, input: HostInput, kept: Option<VaultAuth>) -> VaultHost {
    host_records(id, input, kept)
        .expect("the input converts")
        .host
}

#[test]
fn a_password_host_converts_to_a_vault_record_and_back_to_a_view() {
    let id = Uuid::now_v7();
    let record = record_of(id, password_input(), None);
    assert_eq!(record.id, item_id(id));
    assert_eq!(record.group, None);
    assert_eq!(record.username.as_deref(), Some(USERNAME));
    let view = host_view(&record, None).expect("a password host has a view");
    assert_eq!(view.id, id.to_string());
    assert_eq!(view.name, "Build box");
    assert_eq!(view.auth_kind, AuthKind::Password);
    assert_eq!(view.tags, vec!["ci".to_owned()]);
    assert!(!format!("{view:?}").contains(SECRET_PASSWORD));
}

#[test]
fn an_add_without_a_secret_is_invalid_input() {
    let mut input = password_input();
    input.auth = None;
    let error = host_records(Uuid::now_v7(), input, None)
        .err()
        .expect("add needs a secret");
    assert_eq!(error.code(), ErrorCode::InvalidInput);
}

#[test]
fn an_update_without_a_secret_keeps_the_kept_login() {
    let kept = VaultAuth::Password(SecretString::new(SECRET_PASSWORD.to_owned()));
    let mut input = password_input();
    input.auth = None;
    let record = record_of(Uuid::now_v7(), input, Some(kept));
    let VaultAuth::Password(password) = &record.auth else {
        panic!("expected the kept password");
    };
    assert_eq!(password.expose_secret(), SECRET_PASSWORD);
}

#[test]
fn a_key_login_becomes_a_key_record_that_the_host_refers_to() {
    let id = Uuid::now_v7();
    let records = host_records(id, key_input(), None).expect("a key converts");
    let key = records.key.as_ref().expect("a key record is built");
    let VaultAuth::Key(key_ref) = &records.host.auth else {
        panic!("the host refers to a key");
    };
    assert_eq!(key.id, *key_ref, "the host refers to the key record");
    assert_eq!(key.name, "Key box key", "the label plus ' key'");
    assert_eq!(key.pem.expose_secret(), b"not-a-real-key-test-only");
    assert!(key.passphrase.is_none());
    assert_eq!(records.host.group, None);
    assert_eq!(records.group, None);

    let view = host_view(&records.host, None).expect("a key host has a view");
    assert_eq!(view.auth_kind, AuthKind::Key);
    assert!(!format!("{view:?}").contains("Key box"));
}

#[test]
fn a_group_name_is_passed_to_the_caller_to_resolve() {
    let mut grouped = password_input();
    grouped.group = Some("lab".to_owned());
    let records = host_records(Uuid::now_v7(), grouped, None).expect("a group converts");
    assert_eq!(records.group.as_deref(), Some("lab"));
    assert_eq!(records.host.group, None, "the caller sets the id");
    assert!(records.key.is_none());
}

#[test]
fn a_key_update_without_a_secret_keeps_the_stored_key_reference() {
    let kept_key = ItemId([0x44; 16]);
    let mut input = key_input();
    input.auth = None;
    let record = record_of(Uuid::now_v7(), input, Some(VaultAuth::Key(kept_key)));
    assert!(matches!(record.auth, VaultAuth::Key(key) if key == kept_key));
}

#[test]
fn a_stored_prompt_login_has_no_view_and_no_connect_options() {
    let mut record = record_of(Uuid::now_v7(), password_input(), None);
    record.auth = VaultAuth::Prompt;
    assert!(host_view(&record, None).is_none());
    let error = login_options(record, None).expect_err("a prompt login is not used");
    assert_eq!(error.code(), ErrorCode::NotImplemented);
}

#[test]
fn an_agent_login_has_no_view_and_connects_with_the_agent_method() {
    let mut record = record_of(Uuid::now_v7(), password_input(), None);
    record.auth = VaultAuth::Agent;
    // The UI contract has no agent kind yet, so a stored agent host has no view.
    assert!(host_view(&record, None).is_none());
    let options = login_options(record, None).expect("an agent login connects");
    assert!(format!("{options:?}").contains("Credentials::Agent"));
}

#[test]
fn host_views_come_in_id_order_and_name_their_group() {
    let first = Uuid::now_v7();
    let second = Uuid::now_v7();
    let lab = ItemId([0x55; 16]);
    let mut second_record = record_of(second, password_input(), None);
    second_record.group = Some(lab);
    // The records come in the opposite order to their ids, so the sort does the work.
    let hosts = vec![second_record, record_of(first, password_input(), None)];
    let groups = HashMap::from([(lab, "lab".to_owned())]);
    let views = host_views(hosts, &groups);
    let ids: Vec<String> = views.iter().map(|view| view.id.clone()).collect();
    assert_eq!(ids, vec![first.to_string(), second.to_string()]);
    assert_eq!(views[0].group, None, "the first host has no group");
    assert_eq!(views[1].group.as_deref(), Some("lab"));
}

#[test]
fn a_host_whose_group_is_not_stored_shows_no_group() {
    let mut record = record_of(Uuid::now_v7(), password_input(), None);
    record.group = Some(ItemId([0x66; 16]));
    let views = host_views(vec![record], &HashMap::new());
    assert_eq!(views.len(), 1);
    assert_eq!(views[0].group, None);
}

#[test]
fn login_options_move_the_password_and_need_a_user_name() {
    let record = record_of(Uuid::now_v7(), password_input(), None);
    let options = login_options(record, None).expect("a password login");
    assert!(!format!("{options:?}").contains(SECRET_PASSWORD));
    assert!(!format!("{options:?}").contains(HOSTNAME));

    let mut no_user = record_of(Uuid::now_v7(), password_input(), None);
    no_user.username = None;
    let error = login_options(no_user, None).expect_err("no user name");
    assert_eq!(error.code(), ErrorCode::InvalidInput);
}

#[test]
fn a_key_login_takes_its_key_record_into_the_credentials() {
    let records = host_records(Uuid::now_v7(), key_input(), None).expect("converts");
    let key = records.key.expect("a key record");
    let options = login_options(records.host, Some(key)).expect("a key login");
    let rendered = format!("{options:?}");
    assert!(rendered.contains("Credentials::PrivateKey"));
    assert!(!rendered.contains("not-a-real-key"));
}

#[test]
fn a_key_login_whose_key_record_is_missing_is_not_found() {
    let records = host_records(Uuid::now_v7(), key_input(), None).expect("converts");
    let error = login_options(records.host, None).expect_err("the key record is missing");
    assert_eq!(error.code(), ErrorCode::NotFound);
    assert_eq!(error.detail(), None);
}

#[test]
fn debug_output_shows_no_host_name_user_or_secret() {
    let input = password_input();
    let auth_debug = format!("{:?}", HostAuth::Password(SecretString::new(String::new())));
    let view = HostView {
        id: "id".to_owned(),
        name: "Build box".to_owned(),
        group: None,
        hostname: HOSTNAME.to_owned(),
        port: 22,
        username: USERNAME.to_owned(),
        auth_kind: AuthKind::Password,
        tags: vec![],
    };
    let rendered = [format!("{input:?}"), auth_debug, format!("{view:?}")];
    for text in &rendered {
        assert!(!text.contains(SECRET_PASSWORD), "secret in {text}");
        assert!(!text.contains(HOSTNAME), "host name in {text}");
        assert!(!text.contains(USERNAME), "user name in {text}");
    }
    assert!(format!("{input:?}").contains("Password"));
}

#[test]
fn host_input_deserializes_a_password_from_camel_case_json() {
    let json = json!({
        "name": "Build box",
        "group": null,
        "hostname": HOSTNAME,
        "port": 22,
        "username": USERNAME,
        "tags": ["ci"],
        "auth": { "kind": "password", "password": SECRET_PASSWORD }
    });
    let input: HostInput = serde_json::from_value(json).expect("the contract shape parses");
    assert_eq!(input.group, None);
    assert_eq!(input.tags, vec!["ci".to_owned()]);
    assert_eq!(
        input.auth.as_ref().map(HostAuth::kind),
        Some(AuthKind::Password)
    );
    let Some(HostAuth::Password(password)) = &input.auth else {
        panic!("expected a password");
    };
    assert_eq!(password.expose_secret(), SECRET_PASSWORD);
}

#[test]
fn host_input_reads_a_null_auth_as_none() {
    let json = json!({
        "name": "Build box", "group": null, "hostname": HOSTNAME, "port": 22,
        "username": USERNAME, "tags": [], "auth": null
    });
    let input: HostInput = serde_json::from_value(json).expect("null auth parses");
    assert!(input.auth.is_none());
}

#[test]
fn host_input_deserializes_a_key_with_and_without_a_passphrase() {
    for (passphrase, expected) in [
        (json!(null), None),
        (json!("phrase-sentinel"), Some("phrase-sentinel")),
    ] {
        let json = json!({
            "name": "Key box",
            "group": "ops",
            "hostname": "key.internal.test",
            "port": 2200,
            "username": "keyuser",
            "tags": [],
            "auth": { "kind": "key", "keyPem": "not-a-real-key-test-only", "passphrase": passphrase }
        });
        let input: HostInput = serde_json::from_value(json).expect("the key shape parses");
        let Some(HostAuth::Key {
            key_pem,
            passphrase,
        }) = &input.auth
        else {
            panic!("expected a key");
        };
        assert_eq!(key_pem.expose_secret(), b"not-a-real-key-test-only");
        assert_eq!(
            passphrase.as_ref().map(SecretString::expose_secret),
            expected
        );
    }
}

#[test]
fn a_host_input_without_an_auth_kind_is_refused() {
    let json = json!({
        "name": "x", "group": null, "hostname": "h", "port": 22,
        "username": "u", "tags": [], "auth": { "password": "p" }
    });
    assert!(serde_json::from_value::<HostInput>(json).is_err());
}

#[test]
fn the_view_serializes_with_the_contract_keys() {
    let view = HostView {
        id: "id".to_owned(),
        name: "Key box".to_owned(),
        group: None,
        hostname: "key.internal.test".to_owned(),
        port: 2200,
        username: "keyuser".to_owned(),
        auth_kind: AuthKind::Key,
        tags: vec![],
    };
    let value = serde_json::to_value(&view).expect("serializes");
    assert_eq!(value["authKind"], json!("key"));
    assert_eq!(value["port"], json!(2200));
    assert_eq!(value["group"], json!(null));
    assert_eq!(value["tags"], json!([]));
    let keys: Vec<&str> = value
        .as_object()
        .expect("an object")
        .keys()
        .map(String::as_str)
        .collect();
    for key in [
        "id", "name", "group", "hostname", "port", "username", "authKind", "tags",
    ] {
        assert!(keys.contains(&key), "missing {key}");
    }
    assert_eq!(keys.len(), 8);
}
