//! Item content (ARCHITECTURE section 7.3).
//!
//! Non-secret fields form the in-memory index. Secret fields use the secret
//! types of `betterm_secret`. A struct with a secret field derives neither
//! `Debug`, `Clone`, nor `PartialEq`, and it has no serde impls. Its `Debug`
//! lists the non-secret fields only. The secret fields are read through
//! `expose_secret` in the record encoder alone (M1), never in this module.
//!
//! The item id and the item type belong to this crate. They are written into
//! the encrypted payload only, never into the sync envelope (ADR 0007, Record
//! format).
//!
//! `Snippet` and `PortForward` are milestone M2 (v0.2). They are modeled now
//! so that the record format covers every item type from the start.

use core::fmt;

use betterm_crypto::CryptoError;
use betterm_secret::{SecretBytes, SecretString};

use crate::VaultError;

/// Length in bytes of an item id.
pub(crate) const ITEM_ID_LEN: usize = 16;

/// Identifies an item across its revisions. 16 random bytes, created with the item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ItemId(pub [u8; ITEM_ID_LEN]);

impl ItemId {
    /// Creates a new item id from the OS random source.
    ///
    /// # Errors
    ///
    /// Returns [`VaultError::Crypto`] if the OS random source fails.
    pub fn generate() -> Result<Self, VaultError> {
        let mut bytes = [0u8; ITEM_ID_LEN];
        getrandom::fill(&mut bytes).map_err(|_| VaultError::Crypto(CryptoError::RandomSource))?;
        Ok(Self(bytes))
    }
}

/// Kind of an item. The discriminant is the one-byte encoding written into the encrypted payload
/// (ARCHITECTURE section 14.2, item type encoding).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum ItemType {
    Group = 1,
    Host = 2,
    Identity = 3,
    SshKey = 4,
    Snippet = 5,
    KnownHost = 6,
    PortForward = 7,
    Setting = 8,
}

impl ItemType {
    /// The one-byte encoding written into the encrypted payload.
    #[must_use]
    pub const fn as_byte(self) -> u8 {
        self as u8
    }

    /// Parses the one-byte encoding. Returns `None` for an unknown byte.
    #[must_use]
    pub const fn from_byte(byte: u8) -> Option<Self> {
        match byte {
            1 => Some(Self::Group),
            2 => Some(Self::Host),
            3 => Some(Self::Identity),
            4 => Some(Self::SshKey),
            5 => Some(Self::Snippet),
            6 => Some(Self::KnownHost),
            7 => Some(Self::PortForward),
            8 => Some(Self::Setting),
            _ => None,
        }
    }
}

/// A folder that holds hosts. A host refers to its group by id (`Host::group`). The name is encrypted in
/// the record, and it is unique only by convention: the core finds a group by its exact name before it
/// creates one.
///
/// `Debug` shows the id only, not the name (CLAUDE.md rule 5).
#[derive(Clone, PartialEq, Eq)]
pub struct Group {
    pub id: ItemId,
    /// The name the user sees. It is encrypted in the record.
    pub name: String,
}

impl fmt::Debug for Group {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Group")
            .field("id", &self.id)
            .finish_non_exhaustive()
    }
}

/// A remote machine to connect to (ADR 0009, secret fields).
///
/// `auth` can hold a password, so `Host` derives neither `Debug`, `Clone`, `PartialEq`, nor serde
/// traits (CLAUDE.md rule 11). Its `Debug` lists the id, the group, the port and the auth kind only:
/// the name and the host name are not printed (CLAUDE.md rule 5).
pub struct Host {
    pub id: ItemId,
    /// The name the user sees. It is encrypted in the record.
    pub name: String,
    pub group: Option<ItemId>,
    pub hostname: String,
    pub port: u16,
    pub username: Option<String>,
    pub tags: Vec<String>,
    pub auth: HostAuth,
}

impl fmt::Debug for Host {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Host")
            .field("id", &self.id)
            .field("group", &self.group)
            .field("port", &self.port)
            .field("auth", &self.auth)
            .finish_non_exhaustive()
    }
}

/// How a host authenticates. `Password` holds a secret field, so this enum has no derived `Debug`.
pub enum HostAuth {
    /// Ask the user at connect time. Nothing is stored.
    Prompt,
    /// A password stored in the vault.
    Password(SecretString),
    /// Keys held by the SSH agent.
    Agent,
    /// A private key stored as an [`SshKey`] record with this id. The record holds the secret fields.
    Key(ItemId),
}

impl fmt::Debug for HostAuth {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // The password is never printed, not even redacted: only the kind is shown.
        let kind = match self {
            Self::Prompt => "Prompt",
            Self::Password(_) => "Password",
            Self::Agent => "Agent",
            Self::Key(_) => "Key",
        };
        f.write_str(kind)
    }
}

/// Credentials used to log in to one or more hosts. Holds a secret field: `password`.
pub struct Identity {
    pub id: ItemId,
    pub label: String,
    pub username: String,
    pub password: Option<SecretString>,
    pub ssh_key: Option<ItemId>,
}

impl fmt::Debug for Identity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Identity")
            .field("id", &self.id)
            .field("label", &self.label)
            .field("username", &self.username)
            .field("ssh_key", &self.ssh_key)
            .finish_non_exhaustive()
    }
}

/// An SSH private key with its optional passphrase (ARCHITECTURE section 7.3). Holds secret fields: `pem` and
/// `passphrase`.
///
/// It derives neither `Debug`, `Clone`, `PartialEq`, nor serde traits (CLAUDE.md rule 11). Its `Debug` lists the id
/// and the name only, so no key bytes and no passphrase reach a log.
pub struct SshKey {
    pub id: ItemId,
    /// The name the user sees. It is encrypted in the record.
    pub name: String,
    /// The PEM text of the private key.
    pub pem: SecretBytes,
    /// The passphrase of an encrypted key, or `None` for an unencrypted one.
    pub passphrase: Option<SecretString>,
}

impl fmt::Debug for SshKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SshKey")
            .field("id", &self.id)
            .field("name", &self.name)
            .finish_non_exhaustive()
    }
}

/// A saved command (M2). Holds a secret field: `body`.
pub struct Snippet {
    pub id: ItemId,
    pub name: String,
    pub body: SecretString,
    pub tags: Vec<String>,
    pub group: Option<ItemId>,
}

impl fmt::Debug for Snippet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Snippet")
            .field("id", &self.id)
            .field("name", &self.name)
            .field("tags", &self.tags)
            .field("group", &self.group)
            .finish_non_exhaustive()
    }
}

/// A trusted SSH host key, stored under the vault so that it syncs. Integrity-critical.
///
/// `Debug` omits the host name and the key bytes (CLAUDE.md rule 5).
#[derive(Clone, PartialEq, Eq)]
pub struct KnownHost {
    pub id: ItemId,
    pub hostname: String,
    pub port: u16,
    pub algorithm: String,
    /// Raw public key blob as sent in the SSH handshake.
    pub public_key: Vec<u8>,
    pub fingerprint: String,
    /// Unix seconds when the key was first trusted.
    pub first_seen: i64,
    /// Unix seconds when the key last matched a connection.
    pub last_verified: i64,
    /// Unix seconds when a reset replaced this key, or `None` while it is the key the host presents (DESIGN 5.13).
    /// A replaced key stays in the vault as history, and a connection matches only a key with `None`.
    pub replaced_at: Option<i64>,
}

impl fmt::Debug for KnownHost {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("KnownHost")
            .field("id", &self.id)
            .field("algorithm", &self.algorithm)
            .field("port", &self.port)
            .finish_non_exhaustive()
    }
}

/// Direction of a port forward.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ForwardKind {
    Local,
    Remote,
}

/// A port forward that runs over a host connection (M2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PortForward {
    pub id: ItemId,
    pub label: String,
    /// The host whose connection carries the forward.
    pub host: ItemId,
    pub kind: ForwardKind,
    pub bind_address: String,
    pub bind_port: u16,
    pub target_host: String,
    pub target_port: u16,
}

/// A key-value application setting that syncs with the vault.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Setting {
    pub id: ItemId,
    pub key: String,
    pub value: String,
}

#[cfg(test)]
mod tests {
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
}
