#![forbid(unsafe_code)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]
//! Vault data model, record payloads, the local vault file, and fork detection.
//!
//! Items are plain structures in memory. Secret fields use the secret types of
//! betterm-secret. An item is sealed into a record from betterm-sync before it
//! reaches the file. The file never holds plaintext: each payload is sealed under the
//! Vault Key with the record AAD of ADR 0007, and each wrap of the Vault Key is sealed
//! under the WrapKey or the RecoveryKey.
//!
//! The local vault file (`Vault`) is the M1 folder-vault store: one header, then the records.
//! Forks are never resolved by dropping a side. The user picks the body, and the resolution
//! is a new record (`vault/fork_review.rs`).

mod codec;
mod error;
mod file;
mod merge;
mod model;
mod random;
mod record;
mod store;
mod vault;

pub use error::VaultError;
// The header model is the wire type of betterm-sync. The local file uses its own header layout
// (see `file.rs`), which carries the same fields.
pub use merge::heads;
pub use model::{
    ForwardKind, Group, Host, HostAuth, Identity, ItemId, ItemType, KnownHost, PortForward,
    Setting, Snippet, SshKey,
};
pub use record::{Body, Item, Payload};
pub use store::VaultStore;
pub use vault::{
    AcceptOutcome, ForkHead, ForkedItem, ManifestCheck, RecoveryCode, Vault, new_writer,
};
