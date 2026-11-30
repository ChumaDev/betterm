//! Accepting records another device wrote (ADR 0007, accept rule; ADR 0011, D4). The folder backend stores the bytes.
//! The vault decodes them, checks them against the records it holds, rebuilds the index, and writes the file.

use std::collections::HashSet;

use betterm_sync::RecordId;

use super::index::open_record;
use super::*;

/// What accepting a record did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AcceptOutcome {
    /// The record is new, and the vault now holds it.
    Accepted,
    /// The vault already holds this record with the same bytes. Nothing changed.
    Identical,
    /// A parent of the record is not held yet. The record waits, and the caller offers it again later (ADR 0007).
    Pending,
}

impl Vault {
    /// The bytes of every local record, with the record id that names each one (ADR 0011, D4).
    ///
    /// # Errors
    ///
    /// Returns [`VaultError::Format`] when a record cannot be encoded.
    pub fn record_bytes(&self) -> Result<Vec<(RecordId, Vec<u8>)>, VaultError> {
        self.records
            .iter()
            .map(|record| Ok((record.record_id, file::encode_record_bytes(record)?)))
            .collect()
    }

    /// Accepts a record from its bytes. The record is verified under this vault's key and checked against the records
    /// held, the index is rebuilt, and the file is written before the memory changes. Forks are kept, not resolved,
    /// except identical ones, which settle as the open path settles them.
    ///
    /// # Errors
    ///
    /// Returns [`VaultError::Integrity`] when the bytes do not verify, or when a record with the same id has other
    /// bytes, and [`VaultError::Format`] for bytes that are not one record.
    pub fn accept_record_bytes(&mut self, bytes: &[u8]) -> Result<AcceptOutcome, VaultError> {
        let envelope = file::decode_record_bytes(bytes)?;
        if let Some(held) = self
            .records
            .iter()
            .find(|record| record.record_id == envelope.record_id)
        {
            return if *held == envelope {
                Ok(AcceptOutcome::Identical)
            } else {
                Err(VaultError::Integrity)
            };
        }

        // The record must verify before its parents are considered. A damaged record is an integrity error, not a record
        // that waits for a parent (ADR 0007, Verification).
        open_record(&self.vault_key, &self.header.vault_id, &envelope)?;
        let known: HashSet<RecordId> = self.records.iter().map(|record| record.record_id).collect();
        if envelope
            .parents
            .iter()
            .any(|parent| !known.contains(parent))
        {
            return Ok(AcceptOutcome::Pending);
        }

        let mut candidate = self.records.clone();
        candidate.push(envelope);
        let entries = index_records(&self.vault_key, &self.header.vault_id, &candidate)?;
        let mut header = self.header.clone();
        seal_header(&self.vault_key, &mut header, candidate.len())?;
        let refs: Vec<&RecordEnvelope> = candidate.iter().collect();
        file::write_atomic(&self.path, &file::encode(&header, &refs)?)?;
        self.header = header;
        self.records = candidate;
        self.entries = entries;
        self.settle_identical_forks()?;
        Ok(AcceptOutcome::Accepted)
    }
}
