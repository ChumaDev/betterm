//! Snippets, port forwards and settings (ARCHITECTURE section 7.3; milestone M2 for the first two).

use core::fmt;

use betterm_secret::SecretString;

use super::ids::ItemId;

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
