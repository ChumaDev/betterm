//! The single-file layout of a local vault, and its atomic write (ADR 0006 header, ADR 0007 record format).
//!
//! Every integer is big-endian. The layout:
//!
//! ```text
//! magic            8 bytes   "BMVAULT1", checked exactly
//! vault_id        16 bytes
//! format_version   u32       1
//! header_revision  u64
//! key_epoch        u32       0
//! body_len         u32
//! body             body_len bytes, see below
//! header_mac      32 bytes   HMAC-SHA256 over the header message (see `HeaderState::message`)
//! record_count     u32
//! records          each: record_id 16, revision u64, parent_count u32, parents 16 each,
//!                  key_epoch u32, envelope_version u16, nonce 24, ciphertext_len u32, ciphertext
//!
//! body: kdf_id u8 (1 = Argon2id v1.3), m u32 KiB, t u32, p u32,
//!       salt (u32 length, 16 bytes), password wrap (u32 length, 72 bytes),
//!       recovery wrap (u32 length, 72 bytes)
//! ```
//!
//! A wrap is the 24-byte nonce followed by the XChaCha20-Poly1305 ciphertext of the 32-byte Vault Key
//! and its 16-byte tag: 72 bytes in all. The magic is checked exactly, and every other header byte is
//! covered by the header MAC or by the record AEAD (see `vault.rs`).
//!
//! The header MAC covers the header message: `vault_id`, `format_version`, `header_revision`,
//! `key_epoch` and the body, in that order, with each length prefix that ADR 0007 names. It does not
//! cover the magic, the record count, or the records, which are checked one by one.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::Path;

use betterm_crypto::constants::KEY_LEN;
use betterm_crypto::{KdfParams, NONCE_LEN, validate_kdf_params};
use betterm_sync::{RecordEnvelope, RecordId, VaultId};

use crate::VaultError;
use crate::codec::{Reader, Writer};

mod disk;
mod parse;
#[cfg(test)]
mod vectors;

pub(crate) use disk::{exists, read, write_atomic};
pub(crate) use parse::parse;

/// Eight-byte magic at the start of every vault file.
pub(crate) const MAGIC: &[u8; 8] = b"BMVAULT1";
/// Header format version. A change bumps it, and every wrap binds it (ADR 0006).
pub(crate) const FORMAT_VERSION: u32 = 1;
/// Key epoch of this pass. Rotation is not implemented, so every header and record uses epoch 0.
pub(crate) const KEY_EPOCH: u32 = 0;
/// Envelope layout of this pass (ADR 0007, Record format).
pub(crate) const ENVELOPE_VERSION: u16 = 1;
/// The kdf_id byte for Argon2id v1.3 (ADR 0009).
pub(crate) const KDF_ARGON2ID: u8 = 1;
/// Salt length in bytes (ARCHITECTURE section 7.4).
pub(crate) const SALT_LEN: usize = 16;
/// XChaCha20-Poly1305 tag length in bytes.
const TAG_LEN: usize = 16;
/// Length of a wrapped Vault Key: nonce, 32-byte key, tag.
pub(crate) const WRAP_LEN: usize = NONCE_LEN + KEY_LEN + TAG_LEN;
/// Length of the header MAC.
pub(crate) const MAC_LEN: usize = 32;

/// The parsed header of a vault file. Every field is public data: the salt, the KDF parameters, the
/// wraps and the MAC are not secret.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct HeaderState {
    pub vault_id: VaultId,
    pub header_revision: u64,
    pub kdf: KdfParams,
    pub salt: [u8; SALT_LEN],
    pub password_wrap: Vec<u8>,
    pub recovery_wrap: Vec<u8>,
    pub mac: [u8; MAC_LEN],
}

impl HeaderState {
    /// The bytes the header MAC covers: `vault_id || format_version || header_revision || key_epoch || body`.
    pub(crate) fn message(&self) -> Result<Vec<u8>, VaultError> {
        let mut writer = Writer::new();
        writer.raw(&self.vault_id.0);
        writer.u32(FORMAT_VERSION);
        writer.u64(self.header_revision);
        writer.u32(KEY_EPOCH);
        writer.raw(&self.body()?);
        Ok(writer.finish())
    }

    /// The body: kdf_id, the three Argon2id costs, the salt and both wraps, each length-prefixed.
    fn body(&self) -> Result<Vec<u8>, VaultError> {
        let mut writer = Writer::new();
        writer.u8(KDF_ARGON2ID);
        writer.u32(self.kdf.memory_kib);
        writer.u32(self.kdf.iterations);
        writer.u32(self.kdf.parallelism);
        writer.bytes(&self.salt)?;
        writer.bytes(&self.password_wrap)?;
        writer.bytes(&self.recovery_wrap)?;
        Ok(writer.finish())
    }
}

/// A parsed vault file: the header, and the records in file order.
pub(crate) struct VaultFile {
    pub header: HeaderState,
    pub records: Vec<RecordEnvelope>,
}

/// The associated data of a record: `vault_id || key_epoch || envelope_version || record_id || revision`
/// (ADR 0007, Record format). Integers are big-endian.
pub(crate) fn record_aad(
    vault_id: &VaultId,
    key_epoch: u32,
    envelope_version: u16,
    record_id: &RecordId,
    revision: u64,
) -> Vec<u8> {
    let mut writer = Writer::new();
    writer.raw(&vault_id.0);
    writer.u32(key_epoch);
    writer.u16(envelope_version);
    writer.raw(&record_id.0);
    writer.u64(revision);
    writer.finish()
}

/// The associated data of a wrap: `vault_id || slot label || header_format_version` (ADR 0006, Wraps).
pub(crate) fn slot_aad(vault_id: &VaultId, label: &[u8]) -> Vec<u8> {
    let mut writer = Writer::new();
    writer.raw(&vault_id.0);
    writer.raw(label);
    writer.u32(FORMAT_VERSION);
    writer.finish()
}

/// Encodes a whole file: the header, then the records in the order given.
pub(crate) fn encode(
    header: &HeaderState,
    records: &[&RecordEnvelope],
) -> Result<Vec<u8>, VaultError> {
    let mut writer = Writer::new();
    writer.raw(MAGIC);
    writer.raw(&header.vault_id.0);
    writer.u32(FORMAT_VERSION);
    writer.u64(header.header_revision);
    writer.u32(KEY_EPOCH);
    writer.bytes(&header.body()?)?;
    writer.raw(&header.mac);
    writer.count(records.len())?;
    for record in records {
        encode_record(&mut writer, record)?;
    }
    Ok(writer.finish())
}

fn encode_record(writer: &mut Writer, record: &RecordEnvelope) -> Result<(), VaultError> {
    writer.raw(&record.record_id.0);
    writer.u64(record.revision);
    writer.count(record.parents.len())?;
    for parent in &record.parents {
        writer.raw(&parent.0);
    }
    writer.u32(record.key_epoch);
    writer.u16(record.envelope_version);
    writer.raw(&record.nonce);
    writer.bytes(&record.ciphertext)
}
