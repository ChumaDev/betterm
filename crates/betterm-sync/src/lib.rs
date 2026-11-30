#![forbid(unsafe_code)]
//! Sync wire types and the `SyncBackend` trait for Betterm.
//!
//! This crate has no internal dependencies (ADR 0001, section Dependency rules). It owns the
//! wire format of records, headers, and manifests (ADR 0007). Every
//! encrypted field is opaque bytes here. The envelope names no item: the item id,
//! the item type, and the body are inside the ciphertext, and they belong to
//! betterm-vault. Backends store and return these values without decrypting
//! them. Encryption and decryption live in betterm-vault and betterm-crypto.
//!
//! No decision in this crate reads a revision number (CLAUDE.md rule 12). A
//! record is accepted by its `record_id` and its bytes alone.

mod backend;
mod error;
mod file;
mod header_select;
mod wire;

pub use backend::{Capabilities, SyncBackend};
pub use error::SyncError;
pub use file::names::{
    WriterId, header_file_name, manifest_file_name, parse_header_file_name,
    parse_manifest_file_name, parse_record_file_name, record_file_name,
};
pub use file::{Created, FileBackend, FolderLayout, Subdir};
pub use header_select::{HeaderId, HeaderMeta, SelectError, Selection, select_header};
pub use wire::{
    Cursor, Manifest, NONCE_LEN, PutOutcome, RecordEnvelope, RecordId, RecordPage, VaultHeader,
    VaultId,
};
