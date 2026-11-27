//! Hosts: the input and view types of the UI, and their conversion to and from the vault records (ADR 0002).
//!
//! A host is stored in the vault. This module builds the vault records from the input and reads them back as a view.
//! The password of a host is a [`SecretString`] from input to vault to connect, and no copy of it is made on the way.
//!
//! A key login is stored in its own `SshKey` record, and the host refers to that record by id. The PEM and the
//! passphrase live in the key record only. A group name is stored in a `Group` record, and the host refers to it by
//! id. Connecting loads the key record for one login, and the secret values leave the session with that login.
//!
//! The functions here build records and read views. They do not write: the facade writes the records under the
//! vault lock, so a refused input writes nothing.

use core::fmt;
use std::collections::HashMap;

use betterm_secret::{SecretBytes, SecretString};
use betterm_ssh::{ConnectOptions, Credentials};
use betterm_vault::{Group, Host as VaultHost, HostAuth as VaultAuth, ItemId, SshKey};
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

/// The secret login material of a host, as the UI sends it.
///
/// It derives neither `Clone` nor `PartialEq`, and it has no `Serialize`. Its `Debug` names the kind only.
/// Deserialization reads the secret fields straight into secret types.
pub enum HostAuth {
    /// A login password.
    Password(SecretString),
    /// A private key in PEM text, with the passphrase when the key is encrypted. It is stored as its own record.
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
    /// The group the host sits in, or `None`. The group is found by its exact name, or created when no group has it.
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
    /// Refuses input that cannot connect: an empty name, host name, user name, or group name, a host name with
    /// spaces or control characters, a port of zero, or an empty key. It does not require `auth`, because an update
    /// may keep the stored secret. The error carries no detail, so it names no field.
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
        let blank_group = self.group.as_deref().is_some_and(blank);
        if blank(&self.name)
            || blank(&self.hostname)
            || blank(&self.username)
            || blank_group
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

/// The vault id of a host. A host id is a UUID v7, and the vault item id is the same 16 bytes.
pub(crate) fn item_id(id: Uuid) -> ItemId {
    ItemId(id.into_bytes())
}

/// The records one host input turns into. Nothing is written by the functions that build it.
pub(crate) struct HostRecords {
    /// The host record. Its `group` is `None` until the caller resolves [`HostRecords::group`] to an id.
    pub(crate) host: VaultHost,
    /// The key record of a key login. The host refers to it by id, and it is `None` for a password login.
    pub(crate) key: Option<SshKey>,
    /// The group name the input names, or `None`.
    pub(crate) group: Option<String>,
}

/// Builds the records of a host from input that the caller has not checked yet. `kept` is the login the host keeps
/// when the input sends none (an update); an add passes `None`, and then the input must carry a secret.
///
/// A key login gets a new key record. Its name is the host's label followed by " key", and its PEM and passphrase
/// are moved into it, so no copy is made.
///
/// # Errors
///
/// Returns `invalid-input` for input that fails [`HostInput::validate`], or for a missing login with no kept login
/// to use.
pub(crate) fn host_records(
    id: Uuid,
    input: HostInput,
    kept: Option<VaultAuth>,
) -> Result<HostRecords, CoreError> {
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
    let (auth, key) = match auth {
        Some(HostAuth::Password(password)) => (VaultAuth::Password(password), None),
        Some(HostAuth::Key {
            key_pem,
            passphrase,
        }) => {
            let key_id = item_id(Uuid::now_v7());
            let key = SshKey {
                id: key_id,
                name: format!("{name} key"),
                pem: key_pem,
                passphrase,
            };
            (VaultAuth::Key(key_id), Some(key))
        }
        None => (
            kept.ok_or_else(|| CoreError::of(ErrorCode::InvalidInput))?,
            None,
        ),
    };
    Ok(HostRecords {
        host: VaultHost {
            id: item_id(id),
            name,
            group: None,
            hostname,
            port,
            username: Some(username),
            tags,
            auth,
        },
        key,
        group,
    })
}

/// The group names by id, from the stored groups. A host whose group is not in this map shows no group.
pub(crate) fn group_names(groups: Vec<Group>) -> HashMap<ItemId, String> {
    groups
        .into_iter()
        .map(|group| (group.id, group.name))
        .collect()
}

/// The view of a stored host, with the name of its group (`None` for no group). A login the core cannot use (a
/// prompt or an agent) has no view, because this build never writes one.
pub(crate) fn host_view(host: &VaultHost, group: Option<&str>) -> Option<HostView> {
    let auth_kind = match &host.auth {
        VaultAuth::Password(_) => AuthKind::Password,
        VaultAuth::Key(_) => AuthKind::Key,
        VaultAuth::Prompt | VaultAuth::Agent => return None,
    };
    Some(HostView {
        id: Uuid::from_bytes(host.id.0).to_string(),
        name: host.name.clone(),
        group: group.map(str::to_owned),
        hostname: host.hostname.clone(),
        port: host.port,
        username: host.username.clone().unwrap_or_default(),
        auth_kind,
        tags: host.tags.clone(),
    })
}

/// The views of stored hosts in id order. Ids are UUID v7 values, so that order is creation order. `groups` names
/// the groups of the hosts.
pub(crate) fn host_views(
    mut hosts: Vec<VaultHost>,
    groups: &HashMap<ItemId, String>,
) -> Vec<HostView> {
    hosts.sort_by_key(|host| host.id.0);
    hosts
        .iter()
        .filter_map(|host| {
            let group = host
                .group
                .and_then(|group| groups.get(&group))
                .map(String::as_str);
            host_view(host, group)
        })
        .collect()
}

/// The options for one login to a stored host. The password, or the key and its passphrase, moves into the
/// credentials, so no copy is made. `key` is the key record of a key login, and the caller loads it.
///
/// # Errors
///
/// Returns `not-found` for a key login whose key record is not given, `not-implemented` for a login the core cannot
/// use, and `invalid-input` for a host with no user name.
pub(crate) fn login_options(
    host: VaultHost,
    key: Option<SshKey>,
) -> Result<ConnectOptions, CoreError> {
    let VaultHost {
        hostname,
        port,
        username,
        auth,
        ..
    } = host;
    let credentials = match auth {
        VaultAuth::Password(password) => Credentials::Password(password),
        VaultAuth::Key(_) => {
            let SshKey {
                pem, passphrase, ..
            } = key.ok_or_else(|| CoreError::of(ErrorCode::NotFound))?;
            Credentials::PrivateKey { pem, passphrase }
        }
        VaultAuth::Prompt | VaultAuth::Agent => {
            return Err(CoreError::of(ErrorCode::NotImplemented));
        }
    };
    let username = username.ok_or_else(|| CoreError::of(ErrorCode::InvalidInput))?;
    Ok(ConnectOptions::new(hostname, port, username, credentials))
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
    fn a_stored_prompt_or_agent_login_has_no_view_and_no_connect_options() {
        let mut record = record_of(Uuid::now_v7(), password_input(), None);
        record.auth = VaultAuth::Agent;
        assert!(host_view(&record, None).is_none());
        let error = login_options(record, None).expect_err("an agent login is not used");
        assert_eq!(error.code(), ErrorCode::NotImplemented);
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
}
