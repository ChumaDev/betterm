#![forbid(unsafe_code)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]
//! Vault data model, record payloads, the local store interface, and fork detection.
//!
//! Items are plain structures in memory. Secret fields use the secret types of
//! betterm-secret. Each item is sealed into a record from betterm-sync before it
//! reaches a store or a backend. The vault never stores plaintext, and merge
//! logic works on decrypted payloads, so it never runs on a backend's view alone.
//!
//! Forks are never resolved by dropping a side. The user picks the body, and
//! the resolution is a new record.

mod error;
mod merge;
mod model;
mod record;
mod store;

pub use error::VaultError;
// The header model is the wire type of betterm-sync. The vault reads and writes it, and decodes its
// body in M1.
pub use betterm_sync::VaultHeader;
pub use merge::heads;
pub use model::{
    ForwardKind, Group, Host, Identity, ItemId, ItemType, KnownHost, PortForward, Setting, Snippet,
    SshKey,
};
pub use record::{Body, Item, Payload};
pub use store::VaultStore;
