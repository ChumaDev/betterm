use serde::{Deserialize, Serialize};

use crate::file::names::WriterId;
use crate::header_select::HeaderId;

/// Length in bytes of the XChaCha20-Poly1305 nonce. Equal to `betterm_crypto::NONCE_LEN`.
/// This crate cannot depend on betterm-crypto, so the value is repeated here.
pub const NONCE_LEN: usize = 24;

/// Length in bytes of every identifier in the wire format (ARCHITECTURE section 7.1).
const ID_LEN: usize = 16;

/// Identifies a vault. 16 random bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct VaultId(pub [u8; ID_LEN]);

/// Identifies one immutable record. 16 random bytes, generated once per record and never derived from content.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct RecordId(pub [u8; ID_LEN]);

/// The wire form of one immutable record (ARCHITECTURE section 7.1, ADR 0007, Record format).
///
/// The envelope holds only the plaintext fields below. The item id, the item type, and the body
/// are inside the ciphertext, so a backend cannot tell which item a record belongs to.
///
/// `parents` is sorted, has no duplicates, and never contains `record_id`. `revision` is
/// `1 + max(parent revisions)`. The payload repeats it, and the vault checks that the two match.
/// No sync, storage, or merge decision reads it (CLAUDE.md rule 12).
///
/// `key_epoch` names the key generation that sealed the record. A record whose `key_epoch` is greater
/// than the header's current epoch is pending. A record whose `key_epoch` is lower is superseded
/// history: it is kept and not used for heads. Neither case is an integrity error (ADR 0007, Key
/// epochs and rotation).
///
/// The record AAD is `vault_id || key_epoch || envelope_version || record_id || revision`, with
/// every integer big-endian (ADR 0007, Encoding and Record format).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecordEnvelope {
    pub record_id: RecordId,
    pub revision: u64,
    pub parents: Vec<RecordId>,
    /// Key generation that sealed the record. Compared with the header's current epoch.
    pub key_epoch: u32,
    /// Known values only. The set is decided in M1 (ADR 0007, Record format).
    pub envelope_version: u16,
    pub nonce: [u8; NONCE_LEN],
    /// Ciphertext followed by the 16-byte Poly1305 tag.
    pub ciphertext: Vec<u8>,
}

/// One page of records from `SyncBackend::list_records`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecordPage {
    /// The ids of the records in this page. The bytes of each record come from `get_record`.
    pub records: Vec<RecordId>,
    /// Pass this to the next `list_records` call. `None` means the list is complete.
    pub next_cursor: Option<Cursor>,
}

/// An opaque pull position. The server assigns it inside a serialized write transaction (ADR 0007).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cursor(pub u64);

/// The result of storing a record.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PutOutcome {
    /// The record was absent and is now stored.
    Created,
    /// A record with the same `record_id` and identical bytes was already stored. Nothing changed.
    Identical,
}

/// The vault header (ARCHITECTURE section 7.4). The plain fields are read by the backend.
/// `body` holds the password wrap, the recovery wrap, and any folder KDF parameters. M1 defines its encoding.
/// Each wrap's AAD binds `vault_id`, `header_format_version`, and its slot label (ADR 0006, Wraps and
/// their AAD). The header MAC covers `vault_id`, `header_format_version`, `header_revision`, the KDF
/// salt and parameters where the header holds them, and both wraps. It does not cover the server's
/// RecoveryAuthKey verifier (ADR 0007, Header). Planned (M1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VaultHeader {
    pub vault_id: VaultId,
    /// The identity of this header write. It names the file, and the parents name it (ADR 0011, D10).
    pub header_id: HeaderId,
    /// The device that wrote the header (ADR 0011, D3).
    pub writer: WriterId,
    /// The rotation attempt the header belongs to, or zero for the genesis header (ADR 0011, D2).
    pub attempt_id: [u8; ID_LEN],
    /// The headers this one names as parents: every leaf its writer had seen when it committed (ADR 0011, D3).
    pub parents: Vec<HeaderId>,
    /// Increments only when the header format changes (ADR 0007, Header). Bound into each wrap's AAD.
    pub header_format_version: u32,
    /// Increments on every header write, including a password change (ADR 0007, Header). It is the
    /// `expected_header_revision` of the next `put_header`, and the local high-water mark.
    pub header_revision: u64,
    /// Key generation the header is committed under. Records and manifests carry their own epoch
    /// (ADR 0007, Key epochs and rotation).
    pub key_epoch: u32,
    pub body: Vec<u8>,
}

/// The manifest of one vault version (ARCHITECTURE section 7.5). It hides item deletion status.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manifest {
    /// Plain copy of the sequence in the sealed body. The backend checks it for conditional writes.
    pub sequence: u64,
    /// Key generation that sealed the manifest. Compared with the header's current epoch
    /// (ADR 0007, Key epochs and rotation).
    pub key_epoch: u32,
    pub nonce: [u8; NONCE_LEN],
    /// Ciphertext followed by the 16-byte Poly1305 tag.
    pub ciphertext: Vec<u8>,
}
