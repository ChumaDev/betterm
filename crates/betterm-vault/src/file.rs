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

/// Parses a whole file. Checks the layout only: no key is needed, so no Argon2id runs here.
///
/// # Errors
///
/// Returns [`VaultError::Format`] for a wrong magic, an unsupported version or epoch, a body or record
/// that does not have the layout above, a KDF cost outside the ADR 0009 bounds, or trailing bytes.
pub(crate) fn parse(bytes: &[u8]) -> Result<VaultFile, VaultError> {
    let mut reader = Reader::new(bytes);
    if reader.take(MAGIC.len())? != &MAGIC[..] {
        return Err(VaultError::Format);
    }
    let vault_id = VaultId(reader.array::<16>()?);
    if reader.u32()? != FORMAT_VERSION {
        return Err(VaultError::Format);
    }
    let header_revision = reader.u64()?;
    if reader.u32()? != KEY_EPOCH {
        return Err(VaultError::Format);
    }
    let body = reader.bytes()?;
    let mac = reader.array::<MAC_LEN>()?;
    let record_count = reader.u32()?;
    let mut records = Vec::new();
    for _ in 0..record_count {
        records.push(parse_record(&mut reader)?);
    }
    reader.finish()?;

    let parts = parse_body(body)?;
    Ok(VaultFile {
        header: HeaderState {
            vault_id,
            header_revision,
            kdf: parts.kdf,
            salt: parts.salt,
            password_wrap: parts.password_wrap,
            recovery_wrap: parts.recovery_wrap,
            mac,
        },
        records,
    })
}

struct BodyParts {
    kdf: KdfParams,
    salt: [u8; SALT_LEN],
    password_wrap: Vec<u8>,
    recovery_wrap: Vec<u8>,
}

fn parse_body(body: &[u8]) -> Result<BodyParts, VaultError> {
    let mut reader = Reader::new(body);
    if reader.u8()? != KDF_ARGON2ID {
        return Err(VaultError::Format);
    }
    let memory_kib = reader.u32()?;
    let iterations = reader.u32()?;
    let parallelism = reader.u32()?;
    let kdf = KdfParams {
        memory_kib,
        iterations,
        parallelism,
    };
    validate_kdf_params(&kdf).map_err(|_| VaultError::Format)?;

    let salt_bytes = reader.bytes()?;
    let salt: [u8; SALT_LEN] = salt_bytes.try_into().map_err(|_| VaultError::Format)?;
    let password_wrap = exact_wrap(reader.bytes()?)?;
    let recovery_wrap = exact_wrap(reader.bytes()?)?;
    reader.finish()?;
    Ok(BodyParts {
        kdf,
        salt,
        password_wrap,
        recovery_wrap,
    })
}

fn exact_wrap(bytes: &[u8]) -> Result<Vec<u8>, VaultError> {
    if bytes.len() == WRAP_LEN {
        Ok(bytes.to_vec())
    } else {
        Err(VaultError::Format)
    }
}

fn parse_record(reader: &mut Reader<'_>) -> Result<RecordEnvelope, VaultError> {
    let record_id = RecordId(reader.array::<16>()?);
    let revision = reader.u64()?;
    let parent_count = reader.u32()?;
    let mut parents = Vec::new();
    for _ in 0..parent_count {
        parents.push(RecordId(reader.array::<16>()?));
    }
    let key_epoch = reader.u32()?;
    let envelope_version = reader.u16()?;
    let nonce = reader.array::<NONCE_LEN>()?;
    let ciphertext = reader.bytes()?;
    if ciphertext.len() < TAG_LEN {
        return Err(VaultError::Format);
    }
    Ok(RecordEnvelope {
        record_id,
        revision,
        parents,
        key_epoch,
        envelope_version,
        nonce,
        ciphertext: ciphertext.to_vec(),
    })
}

/// Reads a whole file. A missing file is `NotFound`; any other failure keeps only its kind.
pub(crate) fn read(path: &Path) -> Result<Vec<u8>, VaultError> {
    fs::read(path).map_err(|error| match error.kind() {
        io::ErrorKind::NotFound => VaultError::NotFound,
        kind => VaultError::Io(kind),
    })
}

/// Reports whether something already exists at `path`. A symbolic link counts as existing.
pub(crate) fn exists(path: &Path) -> Result<bool, VaultError> {
    match fs::symlink_metadata(path) {
        Ok(_) => Ok(true),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(VaultError::Io(error.kind())),
    }
}

/// Writes `bytes` to `path` atomically: a temporary file beside it is written and synced, renamed over
/// `path`, and the directory is synced where the platform allows it. A failure leaves the old file in
/// place and removes the temporary file.
pub(crate) fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), VaultError> {
    let file_name = path
        .file_name()
        .ok_or(VaultError::Io(io::ErrorKind::InvalidInput))?;
    let parent = match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => Path::new("."),
    };
    let mut temp_name = std::ffi::OsString::from(".");
    temp_name.push(file_name);
    temp_name.push(".tmp");
    let temp = parent.join(temp_name);

    // A stale temporary file from an interrupted write is replaced.
    let _ = fs::remove_file(&temp);
    let result = write_temp_then_rename(&temp, path, parent, bytes);
    if let Err(error) = result {
        let _ = fs::remove_file(&temp);
        return Err(VaultError::Io(error.kind()));
    }
    Ok(())
}

fn write_temp_then_rename(temp: &Path, path: &Path, parent: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = open_new_private(temp)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    drop(file);
    fs::rename(temp, path)?;
    // Syncing the directory makes the rename durable. Some platforms cannot open a directory, so a
    // failure here is not reported: the rename has already happened.
    if let Ok(directory) = File::open(parent) {
        let _ = directory.sync_all();
    }
    Ok(())
}

/// Creates a new file that only the owner can read or write, where the platform has such permissions.
fn open_new_private(path: &Path) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.open(path)
}
