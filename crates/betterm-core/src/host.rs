//! Hosts, held in memory for the life of the process. This slice writes nothing to disk. Vault persistence is M1.
//!
//! A host's secrets are [`SecretString`] and [`SecretBytes`] values. A login gets fresh copies of them, and the
//! host keeps its own until it is removed or its secret is replaced.

use core::fmt;
use std::collections::BTreeMap;

use betterm_secret::{SecretBytes, SecretString};
use betterm_ssh::{ConnectOptions, Credentials};
use serde::{Deserialize, Deserializer, Serialize};
use uuid::Uuid;

use crate::error::{CoreError, ErrorCode};

/// How a host logs in. It serializes as `"password"` or `"key"`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum AuthKind {
    /// A login password.
    Password,
    /// A private key, with an optional passphrase.
    Key,
}

/// The secret login material of a host.
///
/// It derives neither `Clone` nor `PartialEq`, and it has no `Serialize`. Its `Debug` names the kind only.
/// Deserialization reads the secret fields straight into secret types.
pub enum HostAuth {
    /// A login password.
    Password(SecretString),
    /// A private key in PEM text, with the passphrase when the key is encrypted.
    Key {
        /// The PEM text of the key.
        key_pem: SecretBytes,
        /// The passphrase, or `None` for an unencrypted key.
        passphrase: Option<SecretString>,
    },
}

impl HostAuth {
    /// The kind of login, without the secret.
    #[must_use]
    pub fn kind(&self) -> AuthKind {
        match self {
            Self::Password(_) => AuthKind::Password,
            Self::Key { .. } => AuthKind::Key,
        }
    }

    /// Makes fresh copies of the secrets for one login. Each copy is zeroized when the login drops it. The host
    /// keeps the originals.
    fn credentials(&self) -> Credentials {
        match self {
            Self::Password(password) => {
                Credentials::Password(SecretString::new(password.expose_secret().to_owned()))
            }
            Self::Key {
                key_pem,
                passphrase,
            } => Credentials::PrivateKey {
                pem: SecretBytes::new(key_pem.expose_secret().to_vec()),
                passphrase: passphrase
                    .as_ref()
                    .map(|secret| SecretString::new(secret.expose_secret().to_owned())),
            },
        }
    }
}

impl fmt::Debug for HostAuth {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Password(_) => f.write_str("HostAuth::Password"),
            Self::Key { .. } => f.write_str("HostAuth::Key"),
        }
    }
}

/// The JSON form of [`HostAuth`]: `{ "kind": "password", "password": ... }` or
/// `{ "kind": "key", "keyPem": ..., "passphrase": ... | null }`.
///
/// Each secret field deserializes straight into its secret type, so no plain string is kept.
#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
enum WireAuth {
    Password {
        #[serde(deserialize_with = "secret_text")]
        password: SecretString,
    },
    Key {
        #[serde(rename = "keyPem", deserialize_with = "secret_bytes")]
        key_pem: SecretBytes,
        #[serde(default, deserialize_with = "optional_secret_text")]
        passphrase: Option<SecretString>,
    },
}

fn secret_text<'de, D>(deserializer: D) -> Result<SecretString, D::Error>
where
    D: Deserializer<'de>,
{
    String::deserialize(deserializer).map(SecretString::new)
}

fn secret_bytes<'de, D>(deserializer: D) -> Result<SecretBytes, D::Error>
where
    D: Deserializer<'de>,
{
    String::deserialize(deserializer).map(|pem| SecretBytes::new(pem.into_bytes()))
}

fn optional_secret_text<'de, D>(deserializer: D) -> Result<Option<SecretString>, D::Error>
where
    D: Deserializer<'de>,
{
    Option::<String>::deserialize(deserializer).map(|text| text.map(SecretString::new))
}

/// What the UI sends to add or update a host. It is the contract's `HostInput`, and it deserializes from camelCase
/// JSON.
///
/// `auth` is `None` when the UI sends `null`. `add_host` refuses that. `update_host` keeps the stored secret.
///
/// `Debug` shows the port and the kind of login. It omits the name, the host name, the user name, and the
/// secrets.
pub struct HostInput {
    /// The label shown in the UI.
    pub name: String,
    /// The group the host sits in, or `None`.
    pub group: Option<String>,
    /// The host name or address.
    pub hostname: String,
    /// The TCP port.
    pub port: u16,
    /// The user name to log in as.
    pub username: String,
    /// Free-form tags.
    pub tags: Vec<String>,
    /// The login secret, or `None` to keep the stored secret. Only an update accepts `None`.
    pub auth: Option<HostAuth>,
}

/// The JSON form of [`HostInput`]. It is private, and its only job is to read the input.
///
/// This is the one derived serde impl near a secret. It has no `Serialize`, and every secret field inside it is a
/// secret type.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct WireHostInput {
    name: String,
    group: Option<String>,
    hostname: String,
    port: u16,
    username: String,
    tags: Vec<String>,
    auth: Option<WireAuth>,
}

impl<'de> Deserialize<'de> for HostInput {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        WireHostInput::deserialize(deserializer).map(|wire| Self {
            name: wire.name,
            group: wire.group,
            hostname: wire.hostname,
            port: wire.port,
            username: wire.username,
            tags: wire.tags,
            auth: wire.auth.map(HostAuth::from),
        })
    }
}

impl From<WireAuth> for HostAuth {
    fn from(wire: WireAuth) -> Self {
        match wire {
            WireAuth::Password { password } => Self::Password(password),
            WireAuth::Key {
                key_pem,
                passphrase,
            } => Self::Key {
                key_pem,
                passphrase,
            },
        }
    }
}

impl fmt::Debug for HostInput {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HostInput")
            .field("port", &self.port)
            .field("auth", &self.auth.as_ref().map(HostAuth::kind))
            .finish_non_exhaustive()
    }
}

impl HostInput {
    /// Refuses input that cannot connect: an empty name, host name, or user name, a host name with spaces or
    /// control characters, a port of zero, or an empty key. It does not require `auth`, because an update may keep
    /// the stored secret. The error carries no detail, so it names no field.
    pub(crate) fn validate(&self) -> Result<(), CoreError> {
        let blank = |text: &str| text.trim().is_empty();
        let bad_hostname = self
            .hostname
            .chars()
            .any(|c| c.is_whitespace() || c.is_control());
        let empty_key = matches!(
            self.auth.as_ref(),
            Some(HostAuth::Key { key_pem, .. }) if key_pem.expose_secret().is_empty()
        );
        if blank(&self.name)
            || blank(&self.hostname)
            || blank(&self.username)
            || bad_hostname
            || self.port == 0
            || empty_key
        {
            return Err(CoreError::of(ErrorCode::InvalidInput));
        }
        Ok(())
    }
}

/// A host as the UI sees it. It serializes as the contract's `HostView`, with camelCase keys.
///
/// `Debug` shows the id and the kind of login only, so no host name reaches a log.
#[derive(Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HostView {
    /// The host id, as a UUID string.
    pub id: String,
    /// The label shown in the UI.
    pub name: String,
    /// The group, or `None`.
    pub group: Option<String>,
    /// The host name or address.
    pub hostname: String,
    /// The TCP port.
    pub port: u16,
    /// The user name.
    pub username: String,
    /// The kind of login.
    pub auth_kind: AuthKind,
    /// The tags.
    pub tags: Vec<String>,
}

impl fmt::Debug for HostView {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HostView")
            .field("id", &self.id)
            .field("auth_kind", &self.auth_kind)
            .finish_non_exhaustive()
    }
}

/// One stored host: its id, its fields, and its login secret.
struct HostRecord {
    id: Uuid,
    name: String,
    group: Option<String>,
    hostname: String,
    port: u16,
    username: String,
    tags: Vec<String>,
    auth: HostAuth,
}

impl HostRecord {
    /// Builds the record from input that has passed validation. Input without a secret is refused.
    fn new(id: Uuid, input: HostInput) -> Result<Self, CoreError> {
        let HostInput {
            name,
            group,
            hostname,
            port,
            username,
            tags,
            auth,
        } = input;
        let auth = auth.ok_or_else(|| CoreError::of(ErrorCode::InvalidInput))?;
        Ok(Self {
            id,
            name,
            group,
            hostname,
            port,
            username,
            tags,
            auth,
        })
    }

    fn view(&self) -> HostView {
        HostView {
            id: self.id.to_string(),
            name: self.name.clone(),
            group: self.group.clone(),
            hostname: self.hostname.clone(),
            port: self.port,
            username: self.username.clone(),
            auth_kind: self.auth.kind(),
            tags: self.tags.clone(),
        }
    }
}

impl fmt::Debug for HostRecord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // The record holds a secret, so the debug view names the id and the kind of login only.
        f.debug_struct("HostRecord")
            .field("id", &self.id)
            .field("auth_kind", &self.auth.kind())
            .finish_non_exhaustive()
    }
}

/// The hosts in memory, keyed by id. A `BTreeMap` keeps the listing in id order. Ids are UUID v7 values, so that
/// order is creation order.
#[derive(Debug, Default)]
pub(crate) struct HostStore {
    hosts: BTreeMap<Uuid, HostRecord>,
}

fn not_found() -> CoreError {
    CoreError::of(ErrorCode::NotFound)
}

impl HostStore {
    /// Validates `input`, stores it under a new id, and returns the view. Input without a secret is refused.
    pub(crate) fn add(&mut self, input: HostInput) -> Result<HostView, CoreError> {
        input.validate()?;
        let record = HostRecord::new(Uuid::now_v7(), input)?;
        let view = record.view();
        self.hosts.insert(record.id, record);
        Ok(view)
    }

    /// Replaces the fields of a host. A `None` secret keeps the stored one. The old secret is zeroized when it is
    /// replaced. Input that fails validation leaves the host as it was.
    pub(crate) fn update(&mut self, id: Uuid, input: HostInput) -> Result<HostView, CoreError> {
        let record = self.hosts.get_mut(&id).ok_or_else(not_found)?;
        input.validate()?;
        let HostInput {
            name,
            group,
            hostname,
            port,
            username,
            tags,
            auth,
        } = input;
        record.name = name;
        record.group = group;
        record.hostname = hostname;
        record.port = port;
        record.username = username;
        record.tags = tags;
        if let Some(auth) = auth {
            record.auth = auth;
        }
        Ok(record.view())
    }

    /// Removes the host and drops its secrets, which zeroizes them.
    pub(crate) fn remove(&mut self, id: Uuid) -> Result<(), CoreError> {
        self.hosts.remove(&id).map(drop).ok_or_else(not_found)
    }

    /// Every host, in id order.
    pub(crate) fn list(&self) -> Vec<HostView> {
        self.hosts.values().map(HostRecord::view).collect()
    }

    /// Whether a host with this name and host name is already stored. An import uses it to skip duplicates.
    pub(crate) fn has(&self, name: &str, hostname: &str) -> bool {
        self.hosts
            .values()
            .any(|record| record.name == name && record.hostname == hostname)
    }

    /// The options for one login to the host. The secrets in them are fresh copies.
    pub(crate) fn connect_options(&self, id: Uuid) -> Result<ConnectOptions, CoreError> {
        let record = self.hosts.get(&id).ok_or_else(not_found)?;
        Ok(ConnectOptions::new(
            record.hostname.clone(),
            record.port,
            record.username.clone(),
            record.auth.credentials(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    const SECRET_PASSWORD: &str = "pw-sentinel-7f3a";
    const HOSTNAME: &str = "db.internal.test";
    const USERNAME: &str = "operator-sentinel";

    fn password_input() -> HostInput {
        HostInput {
            name: "Build box".to_owned(),
            group: Some("lab".to_owned()),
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

    /// The stored password of a host, for the tests that check a secret was kept or replaced.
    fn stored_password(store: &HostStore, id: Uuid) -> String {
        match &store.hosts[&id].auth {
            HostAuth::Password(password) => password.expose_secret().to_owned(),
            HostAuth::Key { .. } => panic!("expected a password"),
        }
    }

    #[test]
    fn an_added_host_is_listed_with_its_view() {
        let mut store = HostStore::default();
        let view = store.add(password_input()).expect("valid input");
        assert_eq!(view.name, "Build box");
        assert_eq!(view.group.as_deref(), Some("lab"));
        assert_eq!(view.auth_kind, AuthKind::Password);
        assert_eq!(store.list(), vec![view]);
    }

    #[test]
    fn a_removed_host_is_gone_and_a_second_removal_is_not_found() {
        let mut store = HostStore::default();
        let view = store.add(password_input()).expect("valid input");
        let id = Uuid::parse_str(&view.id).expect("a UUID");
        store.remove(id).expect("first removal succeeds");
        assert!(store.list().is_empty());
        let again = store.remove(id).expect_err("second removal fails");
        assert_eq!(again.code(), ErrorCode::NotFound);
        assert_eq!(again.detail(), None);
    }

    #[test]
    fn a_list_holds_every_added_host() {
        let mut store = HostStore::default();
        store.add(password_input()).expect("valid input");
        store.add(key_input()).expect("valid input");
        let views = store.list();
        assert_eq!(views.len(), 2);
        assert_eq!(views[1].auth_kind, AuthKind::Key);
    }

    #[test]
    fn invalid_input_is_refused_and_nothing_is_stored() {
        let cases: Vec<fn(&mut HostInput)> = vec![
            |input| input.name = "   ".to_owned(),
            |input| input.hostname = String::new(),
            |input| input.hostname = "two words".to_owned(),
            |input| input.username.clear(),
            |input| input.port = 0,
        ];
        for mutate in cases {
            let mut input = password_input();
            mutate(&mut input);
            let mut store = HostStore::default();
            let error = store.add(input).expect_err("invalid input is refused");
            assert_eq!(error.code(), ErrorCode::InvalidInput);
            assert_eq!(error.detail(), None);
            assert!(store.list().is_empty());
        }
    }

    #[test]
    fn an_add_without_a_secret_is_invalid_input() {
        let mut input = password_input();
        input.auth = None;
        let mut store = HostStore::default();
        let error = store.add(input).expect_err("add needs a secret");
        assert_eq!(error.code(), ErrorCode::InvalidInput);
        assert!(store.list().is_empty());
    }

    #[test]
    fn an_empty_key_is_refused() {
        let mut input = key_input();
        input.auth = Some(HostAuth::Key {
            key_pem: SecretBytes::new(Vec::new()),
            passphrase: None,
        });
        let error = HostStore::default()
            .add(input)
            .expect_err("empty key is refused");
        assert_eq!(error.code(), ErrorCode::InvalidInput);
    }

    #[test]
    fn an_update_replaces_the_fields_and_keeps_the_secret_when_auth_is_none() {
        let mut store = HostStore::default();
        let view = store.add(password_input()).expect("valid input");
        let id = Uuid::parse_str(&view.id).expect("a UUID");

        let mut input = password_input();
        input.name = "Renamed".to_owned();
        input.port = 2222;
        input.tags = Vec::new();
        input.auth = None;
        let updated = store.update(id, input).expect("the host exists");

        assert_eq!(updated.id, view.id);
        assert_eq!(updated.name, "Renamed");
        assert_eq!(updated.port, 2222);
        assert!(updated.tags.is_empty());
        assert_eq!(updated.auth_kind, AuthKind::Password);
        assert_eq!(stored_password(&store, id), SECRET_PASSWORD);
        assert_eq!(store.list(), vec![updated]);
    }

    #[test]
    fn an_update_with_a_secret_replaces_it_and_can_change_the_kind() {
        let mut store = HostStore::default();
        let view = store.add(password_input()).expect("valid input");
        let id = Uuid::parse_str(&view.id).expect("a UUID");

        let updated = store.update(id, key_input()).expect("the host exists");
        assert_eq!(updated.auth_kind, AuthKind::Key);
        assert_eq!(updated.hostname, "key.internal.test");
        assert!(matches!(store.hosts[&id].auth, HostAuth::Key { .. }));
    }

    #[test]
    fn an_update_of_an_unknown_host_is_not_found() {
        let mut store = HostStore::default();
        let error = store
            .update(Uuid::nil(), password_input())
            .expect_err("no such host");
        assert_eq!(error.code(), ErrorCode::NotFound);
        assert_eq!(error.detail(), None);
    }

    #[test]
    fn an_invalid_update_leaves_the_stored_host_unchanged() {
        let mut store = HostStore::default();
        let view = store.add(password_input()).expect("valid input");
        let id = Uuid::parse_str(&view.id).expect("a UUID");

        let mut input = password_input();
        input.port = 0;
        input.name = "Changed".to_owned();
        let error = store.update(id, input).expect_err("port zero is refused");
        assert_eq!(error.code(), ErrorCode::InvalidInput);
        assert_eq!(store.list(), vec![view]);
        assert_eq!(stored_password(&store, id), SECRET_PASSWORD);
    }

    #[test]
    fn has_matches_on_name_and_host_name_together() {
        let mut store = HostStore::default();
        store.add(password_input()).expect("valid input");
        assert!(store.has("Build box", HOSTNAME));
        assert!(!store.has("Build box", "other.internal.test"));
        assert!(!store.has("Other", HOSTNAME));
    }

    #[test]
    fn debug_output_shows_no_host_name_user_or_secret() {
        let input = password_input();
        let mut store = HostStore::default();
        let view = store.add(password_input()).expect("valid input");
        let id = Uuid::parse_str(&view.id).expect("a UUID");
        let rendered = [
            format!("{input:?}"),
            format!("{:?}", HostAuth::Password(SecretString::new(String::new()))),
            format!("{view:?}"),
            format!("{store:?}"),
            format!("{:?}", store.hosts[&id]),
        ];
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
        let view = HostStore::default().add(key_input()).expect("valid input");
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

    #[test]
    fn connect_options_copy_the_secret_and_leave_the_host_intact() {
        let mut store = HostStore::default();
        let view = store.add(password_input()).expect("valid input");
        let id = Uuid::parse_str(&view.id).expect("a UUID");
        let first = store.connect_options(id).expect("host exists");
        let second = store.connect_options(id).expect("the host is still there");
        assert_eq!(format!("{first:?}"), format!("{second:?}"));
        assert_eq!(store.list(), vec![view]);
    }

    #[test]
    fn connect_options_for_an_unknown_host_are_not_found() {
        let error = HostStore::default()
            .connect_options(Uuid::nil())
            .expect_err("no such host");
        assert_eq!(error.code(), ErrorCode::NotFound);
    }
}
