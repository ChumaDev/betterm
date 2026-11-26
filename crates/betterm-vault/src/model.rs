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

use betterm_secret::{SecretBytes, SecretString};

/// Length in bytes of an item id.
const ITEM_ID_LEN: usize = 16;

/// Identifies an item across its revisions. 16 random bytes, created with the item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ItemId(pub [u8; ITEM_ID_LEN]);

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

/// A folder that holds hosts. Groups nest through `parent`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Group {
    pub id: ItemId,
    pub name: String,
    pub parent: Option<ItemId>,
    pub notes: String,
}

/// A remote machine to connect to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Host {
    pub id: ItemId,
    pub label: String,
    pub hostname: String,
    pub port: u16,
    /// Overrides the username of the identity, when set.
    pub username: Option<String>,
    pub group: Option<ItemId>,
    pub identity: Option<ItemId>,
    pub tags: Vec<String>,
    pub notes: String,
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

/// A public key and its metadata. Holds secret fields: `private_key` and `passphrase`.
pub struct SshKey {
    pub id: ItemId,
    pub label: String,
    /// Algorithm name, for example "ssh-ed25519".
    pub algorithm: String,
    /// OpenSSH public key line.
    pub public_key: String,
    /// SHA-256 fingerprint of the public key.
    pub fingerprint: String,
    pub private_key: Option<SecretBytes>,
    pub passphrase: Option<SecretString>,
}

impl fmt::Debug for SshKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SshKey")
            .field("id", &self.id)
            .field("label", &self.label)
            .field("algorithm", &self.algorithm)
            .field("public_key", &self.public_key)
            .field("fingerprint", &self.fingerprint)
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
#[derive(Debug, Clone, PartialEq, Eq)]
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
    fn unknown_item_type_bytes_are_rejected() {
        assert_eq!(ItemType::from_byte(0), None);
        assert_eq!(ItemType::from_byte(9), None);
        assert_eq!(ItemType::from_byte(u8::MAX), None);
    }
}
