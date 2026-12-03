//! Hand-written binary encoding of the decrypted payload (ADR 0007, Record format).
//!
//! Every integer is big-endian and fixed-width. Strings and byte fields carry a u32 length. No serde
//! crate touches this encoding, so a secret field never reaches a generic serializer (CLAUDE.md rule 4).
//!
//! The encoder reads secret fields through `expose_secret`, and only here (CLAUDE.md rule 11). The
//! encoded bytes hold plaintext secrets, so they are returned in a `Zeroizing` buffer. Reallocation
//! while the buffer grows can leave earlier copies in freed memory; `SecretString::new` documents the
//! same limit.

use betterm_sync::RecordId;
use zeroize::Zeroizing;

use crate::{
    Body, Group, Host, HostAuth, Item, ItemId, ItemType, KnownHost, Payload, SshKey, VaultError,
};

const ID_LEN: usize = 16;

/// Body tag of an item body.
const BODY_ITEM: u8 = 0;
/// Body tag of a deletion.
const BODY_TOMBSTONE: u8 = 1;

const AUTH_PROMPT: u8 = 0;
const AUTH_PASSWORD: u8 = 1;
const AUTH_AGENT: u8 = 2;
/// Auth tag of a key login: the 16-byte id of the `SshKey` record that holds the key.
const AUTH_KEY: u8 = 3;

/// Presence tag of an optional field that is absent. It is followed by nothing.
const OPTIONAL_ABSENT: u8 = 0;
/// Presence tag of an optional field that is present. The field follows it.
const OPTIONAL_PRESENT: u8 = 1;

/// Encodes a payload. The item types with an encoding in this pass are Group, Host, SshKey and KnownHost.
///
/// # Errors
///
/// Returns [`VaultError::NotImplemented`] for any other item type, and [`VaultError::Integrity`] when
/// the body does not belong to the payload's item id or item type.
pub(crate) fn encode_payload(payload: &Payload) -> Result<Zeroizing<Vec<u8>>, VaultError> {
    let mut writer = Writer::new();
    writer.raw(&payload.item_id.0);
    writer.u8(payload.item_type.as_byte());
    writer.raw(&payload.record_id.0);
    writer.u64(payload.revision);
    writer.count(payload.parents.len())?;
    for parent in &payload.parents {
        writer.raw(&parent.0);
    }
    write_body(&mut writer, payload)?;
    Ok(Zeroizing::new(writer.finish()))
}

/// The body of a payload, without the record fields. Two records with equal body bytes hold the same content
/// (ADR 0007, identical-body forks).
pub(crate) fn body_bytes(payload: &Payload) -> Result<Zeroizing<Vec<u8>>, VaultError> {
    let mut writer = Writer::new();
    write_body(&mut writer, payload)?;
    Ok(Zeroizing::new(writer.finish()))
}

/// Writes the body tag and the body of a payload.
fn write_body(writer: &mut Writer, payload: &Payload) -> Result<(), VaultError> {
    match &payload.body {
        Body::Tombstone => writer.u8(BODY_TOMBSTONE),
        Body::Item(item) => {
            if item.id() != payload.item_id || item.item_type() != payload.item_type {
                return Err(VaultError::Integrity);
            }
            writer.u8(BODY_ITEM);
            encode_item(writer, item)?;
        }
    }
    Ok(())
}

/// Decodes a payload. The caller checks it against the envelope (`Payload::check_against`).
///
/// # Errors
///
/// Returns [`VaultError::Format`] for any byte sequence that is not a valid payload.
pub(crate) fn decode_payload(bytes: &[u8]) -> Result<Payload, VaultError> {
    let mut reader = Reader::new(bytes);
    let item_id = ItemId(reader.array::<ID_LEN>()?);
    let item_type = ItemType::from_byte(reader.u8()?).ok_or(VaultError::Format)?;
    let record_id = RecordId(reader.array::<ID_LEN>()?);
    let revision = reader.u64()?;
    let parent_count = reader.u32()?;
    let mut parents = Vec::new();
    for _ in 0..parent_count {
        parents.push(RecordId(reader.array::<ID_LEN>()?));
    }
    let body = match reader.u8()? {
        BODY_TOMBSTONE => Body::Tombstone,
        BODY_ITEM => Body::Item(decode_item(&mut reader, item_type)?),
        _ => return Err(VaultError::Format),
    };
    reader.finish()?;
    Ok(Payload {
        record_id,
        item_id,
        item_type,
        parents,
        revision,
        body,
    })
}

mod items;
mod primitives;

use items::{decode_item, encode_item};
pub(crate) use primitives::{Reader, Writer};

#[cfg(test)]
#[path = "codec/tests.rs"]
mod tests;
