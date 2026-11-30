//! The layout of a manifest: its plain fields, its associated data and its plaintext body (ADR 0007, Manifest).

use betterm_sync::{NONCE_LEN, RecordId, VaultId};

use crate::VaultError;
use crate::codec::{Reader, Writer};
use crate::model::{ITEM_ID_LEN, ItemId};

/// The label of the manifest AAD (ADR 0007, Manifest).
const LABEL: &[u8] = b"manifest";
/// Bytes of the plain fields: `key_epoch` (u32), `sequence` (u64) and the nonce.
const PLAIN_LEN: usize = 4 + 8 + NONCE_LEN;
/// The Poly1305 tag at the end of the ciphertext.
const TAG_LEN: usize = 16;

/// One item of a manifest: its id and its sorted heads.
pub(super) type Entries = Vec<(ItemId, Vec<RecordId>)>;

/// The plain fields of a manifest file: `key_epoch`, `sequence`, the nonce and the ciphertext.
pub(super) type PlainFields<'a> = (u32, u64, [u8; NONCE_LEN], &'a [u8]);

/// The plain fields of a manifest file: `key_epoch`, `sequence`, the nonce and the ciphertext (ADR 0007, Manifest).
pub(super) fn plain_fields(bytes: &[u8]) -> Result<PlainFields<'_>, VaultError> {
    let (head, ciphertext) = bytes
        .split_at_checked(PLAIN_LEN)
        .ok_or(VaultError::Format)?;
    if ciphertext.len() < TAG_LEN {
        return Err(VaultError::Format);
    }
    let mut reader = Reader::new(head);
    let key_epoch = reader.u32()?;
    let sequence = reader.u64()?;
    let nonce = reader.array::<NONCE_LEN>()?;
    reader.finish()?;
    Ok((key_epoch, sequence, nonce, ciphertext))
}

/// The associated data: `vault_id || key_epoch || "manifest" || sequence` (ADR 0007, Manifest).
pub(super) fn manifest_aad(vault_id: &VaultId, key_epoch: u32, sequence: u64) -> Vec<u8> {
    let mut writer = Writer::new();
    writer.raw(&vault_id.0);
    writer.u32(key_epoch);
    writer.raw(LABEL);
    writer.u64(sequence);
    writer.finish()
}

/// The plaintext body: `sequence`, then a count of items, then each item's id and a count of heads with the heads.
pub(super) fn encode_body(sequence: u64, entries: &Entries) -> Result<Vec<u8>, VaultError> {
    let mut writer = Writer::new();
    writer.u64(sequence);
    writer.count(entries.len())?;
    for (item_id, heads) in entries {
        writer.raw(&item_id.0);
        writer.count(heads.len())?;
        for head in heads {
            writer.raw(&head.0);
        }
    }
    Ok(writer.finish())
}

/// Reads the body. Items and heads must each be sorted by id with no repeats, or the body is malformed.
pub(super) fn decode_body(bytes: &[u8]) -> Result<(u64, Entries), VaultError> {
    let mut reader = Reader::new(bytes);
    let sequence = reader.u64()?;
    let item_count = usize::try_from(reader.u32()?).map_err(|_| VaultError::Format)?;
    let mut entries: Entries = Vec::new();
    for _ in 0..item_count {
        let item_id = ItemId(reader.array::<{ ITEM_ID_LEN }>()?);
        let head_count = usize::try_from(reader.u32()?).map_err(|_| VaultError::Format)?;
        let mut heads = Vec::new();
        for _ in 0..head_count {
            heads.push(RecordId(reader.array::<16>()?));
        }
        if !heads.windows(2).all(|pair| pair[0].0 < pair[1].0) {
            return Err(VaultError::Format);
        }
        entries.push((item_id, heads));
    }
    reader.finish()?;
    if !entries.windows(2).all(|pair| pair[0].0.0 < pair[1].0.0) {
        return Err(VaultError::Format);
    }
    Ok((sequence, entries))
}
