//! Hosts, groups, identities, SSH keys and known host keys (ARCHITECTURE section 7.3).

use core::fmt;

use betterm_secret::{SecretBytes, SecretString};

use super::ids::ItemId;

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
