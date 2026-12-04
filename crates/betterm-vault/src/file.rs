//! The single-file layout of a local vault, and its atomic write (ADR 0006 header, ADR 0007 record format).
//!
//! Every integer is big-endian. The layout:
//!
//! ```text
//! magic            8 bytes   "BMVAULT1", checked exactly
//! vault_id        16 bytes
//! format_version   u32       2
//! header_id       16
//! writer          16
//! header_revision  u64
//! key_epoch        u32       0
//! attempt_id      16
//! parent_count     u32       at most 64
//! parents         16 each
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
//! The header MAC covers the header message: `vault_id`, `format_version`, `header_id`, `writer`,
//! `header_revision`, `key_epoch`, `attempt_id`, the parent list, the body and the record count, in that order
//! (ADR 0011, D2 and D10). It does not cover the magic. Each record is checked on its own, and the count makes a
//! removed or added record fail the MAC.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::Path;

use betterm_crypto::constants::KEY_LEN;
use betterm_crypto::{KdfParams, NONCE_LEN, validate_kdf_params};
use betterm_sync::{HeaderId, RecordEnvelope, RecordId, VaultId, WriterId};

use crate::VaultError;
use crate::codec::{Reader, Writer};

mod disk;
mod header;
mod lock;
mod parse;
#[cfg(test)]
mod vectors;

pub(crate) use header::{ATTEMPT_ID_LEN, HeaderState, MAX_PARENTS};

pub(crate) use disk::{exists, read, write_atomic, write_new};
pub(crate) use lock::VaultLock;
pub(crate) use parse::{parse, parse_header};

/// Eight-byte magic at the start of every vault file.
pub(crate) const MAGIC: &[u8; 8] = b"BMVAULT1";
/// Header format version. A change bumps it, and every wrap binds it (ADR 0006). Version 2 adds the header id, the
/// writer, the attempt id and the parent list (ADR 0011, D10).
pub(crate) const FORMAT_VERSION: u32 = 2;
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
    write_header(&mut writer, header)?;
    writer.count(records.len())?;
    for record in records {
        encode_record(&mut writer, record)?;
    }
    Ok(writer.finish())
}

/// Encodes a header on its own, as a folder header file holds it: the header of a vault file with no records
/// (ADR 0011, D4).
pub(crate) fn encode_header(header: &HeaderState) -> Result<Vec<u8>, VaultError> {
    let mut writer = Writer::new();
    write_header(&mut writer, header)?;
    Ok(writer.finish())
}

/// The header part of a file, in the order the header MAC covers (ADR 0011, D10).
fn write_header(writer: &mut Writer, header: &HeaderState) -> Result<(), VaultError> {
    writer.raw(MAGIC);
    writer.raw(&header.vault_id.0);
    writer.u32(FORMAT_VERSION);
    writer.raw(&header.header_id.0);
    writer.raw(header.writer.as_bytes());
    writer.u64(header.header_revision);
    writer.u32(KEY_EPOCH);
    writer.raw(&header.attempt_id);
    header.write_parents(writer)?;
    writer.bytes(&header.body()?)?;
    writer.raw(&header.mac);
    Ok(())
}

/// Encodes one record on its own: the bytes a folder record file holds (ADR 0011, D4).
pub(crate) fn encode_record_bytes(record: &RecordEnvelope) -> Result<Vec<u8>, VaultError> {
    let mut writer = Writer::new();
    encode_record(&mut writer, record)?;
    Ok(writer.finish())
}

/// Decodes one record from the bytes a folder record file holds. The bytes must hold exactly one record.
pub(crate) fn decode_record_bytes(bytes: &[u8]) -> Result<RecordEnvelope, VaultError> {
    let mut reader = Reader::new(bytes);
    let record = parse::parse_record(&mut reader)?;
    reader.finish()?;
    Ok(record)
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
