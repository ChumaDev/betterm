//! The header of a vault file: the fields the header MAC covers, and the MAC message (ADR 0011, D2 and D10).
//!
//! Every field here is public data: the salt, the KDF parameters, the wraps, the identifiers and the MAC are not secret.

use betterm_sync::{HeaderId, HeaderMeta, VaultId, WriterId};

use super::{FORMAT_VERSION, KDF_ARGON2ID, KEY_EPOCH, MAC_LEN, SALT_LEN};
use crate::VaultError;
use crate::codec::Writer;
use betterm_crypto::KdfParams;

/// Length of an attempt id (ADR 0011, D2). The genesis header carries the zero id, which means no rotation attempt.
pub(crate) const ATTEMPT_ID_LEN: usize = 16;

/// The most parents a header may name (ADR 0011, D10). A correct writer names the leaves it saw, and a folder holds
/// few of them, so the bound is far above what a writer produces. It bounds the allocation in the parser.
pub(crate) const MAX_PARENTS: usize = 64;

/// The parsed header of a vault file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct HeaderState {
    pub vault_id: VaultId,
    /// The identity of this header write: 16 random bytes, new for every write (ADR 0011, D10).
    pub header_id: HeaderId,
    /// The device that wrote the header (ADR 0011, D3).
    pub writer: WriterId,
    /// The rotation attempt this header belongs to, or zero for the genesis header (ADR 0011, D2).
    pub attempt_id: [u8; ATTEMPT_ID_LEN],
    /// The headers this one names as parents: the leaves its writer had seen when it committed (ADR 0011, D3).
    pub parents: Vec<HeaderId>,
    /// The value `If-Match` checks. It is not a rollback mark, and no decision reads it (ADR 0011, D3 and D8).
    pub header_revision: u64,
    pub kdf: KdfParams,
    pub salt: [u8; SALT_LEN],
    pub password_wrap: Vec<u8>,
    pub recovery_wrap: Vec<u8>,
    pub mac: [u8; MAC_LEN],
}

impl HeaderState {
    /// What header selection reads from this header: its id, writer, parents and key epoch (ADR 0011, D3).
    pub(crate) fn selection_meta(&self) -> HeaderMeta {
        HeaderMeta {
            id: self.header_id,
            writer: self.writer,
            parents: self.parents.clone(),
            key_epoch: KEY_EPOCH,
        }
    }

    /// The bytes the header MAC covers, in order (ADR 0011, D2 and D10):
    /// `vault_id || format_version || header_id || writer || header_revision || key_epoch || attempt_id || parents || body`
    /// `|| record_count`.
    ///
    /// `record_count` is the number of records in the file the header heads. A folder header file holds no records, so
    /// its count is zero. Without the count, a file with its last record cut away would still verify.
    ///
    /// # Errors
    ///
    /// Returns [`VaultError::Format`] when a field cannot be encoded, for example a wrap longer than its length prefix.
    pub(crate) fn message(&self, record_count: usize) -> Result<Vec<u8>, VaultError> {
        let mut writer = Writer::new();
        writer.raw(&self.vault_id.0);
        writer.u32(FORMAT_VERSION);
        writer.raw(&self.header_id.0);
        writer.raw(self.writer.as_bytes());
        writer.u64(self.header_revision);
        writer.u32(KEY_EPOCH);
        writer.raw(&self.attempt_id);
        self.write_parents(&mut writer)?;
        writer.raw(&self.body()?);
        writer.count(record_count)?;
        Ok(writer.finish())
    }

    /// The parent list: a u32 count, then each 16-byte header id.
    pub(crate) fn write_parents(&self, writer: &mut Writer) -> Result<(), VaultError> {
        // The parser refuses more than MAX_PARENTS, so the writer must not produce such a file (ADR 0011, D10).
        if self.parents.len() > MAX_PARENTS {
            return Err(VaultError::Format);
        }
        writer.count(self.parents.len())?;
        for parent in &self.parents {
            writer.raw(&parent.0);
        }
        Ok(())
    }

    /// The body: kdf_id, the three Argon2id costs, the salt and both wraps, each length-prefixed.
    pub(crate) fn body(&self) -> Result<Vec<u8>, VaultError> {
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
