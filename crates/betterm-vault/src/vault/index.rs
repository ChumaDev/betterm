//! Opening a record and building the index: the heads of each item, and the checks on parents (ADR 0007).

use super::*;
use crate::codec::body_bytes;

/// Opens and checks one record: the AEAD tag under the record AAD, the payload, and the repeated fields.
pub(super) fn open_record(
    vault_key: &VaultKey,
    vault_id: &VaultId,
    envelope: &RecordEnvelope,
) -> Result<Payload, VaultError> {
    let aad = record_aad(
        vault_id,
        envelope.key_epoch,
        envelope.envelope_version,
        &envelope.record_id,
        envelope.revision,
    );
    let sealed = Sealed {
        nonce: envelope.nonce,
        ciphertext: envelope.ciphertext.clone(),
    };
    let plaintext = aead_open(vault_key, &aad, &sealed).map_err(|_| VaultError::Integrity)?;
    let payload = decode_payload(plaintext.expose_secret())?;
    payload.check_against(envelope)?;
    Ok(payload)
}

/// Builds the item index from the records. Every record is opened here, so a bad record fails the open.
///
/// An item may have one head, or several. A head is a record that no other record of the same item lists as a
/// parent. Heads whose bodies differ are a fork: the item is kept and marked `forked`. Heads whose bodies are equal are
/// one version, and the item is not marked (ADR 0012). Every parent must be a record of the same item, listed once and in
/// byte order. A file that breaks that rule is an integrity error (ADR 0007, Record format; ADR 0012).
pub(super) fn index_records(
    vault_key: &VaultKey,
    vault_id: &VaultId,
    records: &[RecordEnvelope],
) -> Result<Vec<Entry>, VaultError> {
    let mut seen = HashSet::with_capacity(records.len());
    let mut payloads = Vec::with_capacity(records.len());
    for envelope in records {
        if !seen.insert(envelope.record_id) {
            return Err(VaultError::Integrity);
        }
        if envelope.key_epoch != KEY_EPOCH || envelope.envelope_version != ENVELOPE_VERSION {
            return Err(VaultError::Format);
        }
        payloads.push(open_record(vault_key, vault_id, envelope)?);
    }

    let mut members: HashMap<ItemId, Vec<usize>> = HashMap::new();
    let mut item_order = Vec::new();
    for (index, payload) in payloads.iter().enumerate() {
        let slot = members.entry(payload.item_id).or_default();
        if slot.is_empty() {
            item_order.push(payload.item_id);
        }
        slot.push(index);
    }

    let mut entries = Vec::with_capacity(item_order.len());
    for item_id in item_order {
        let indices = members.get(&item_id).ok_or(VaultError::Integrity)?;
        let &first = indices.first().ok_or(VaultError::Integrity)?;
        let item_type = payloads[first].item_type;
        let own: HashSet<RecordId> = indices.iter().map(|&i| payloads[i].record_id).collect();

        let mut referenced = HashSet::new();
        for &index in indices {
            let payload = &payloads[index];
            if payload.item_type != item_type || !parents_are_well_formed(payload, &own) {
                return Err(VaultError::Integrity);
            }
            referenced.extend(payload.parents.iter().copied());
        }

        let heads: Vec<usize> = indices
            .iter()
            .copied()
            .filter(|&index| !referenced.contains(&payloads[index].record_id))
            .collect();
        let &first_head = heads.first().ok_or(VaultError::Integrity)?;
        let head_payload = &payloads[first_head];
        let mut head_ids: Vec<RecordId> = heads.iter().map(|&i| payloads[i].record_id).collect();
        head_ids.sort_by_key(|id| id.0);
        entries.push(Entry {
            item_id,
            item_type,
            head: head_payload.record_id,
            head_index: first_head,
            heads: head_ids,
            revision: heads
                .iter()
                .map(|&index| payloads[index].revision)
                .max()
                .unwrap_or(head_payload.revision),
            live: heads
                .iter()
                .any(|&index| matches!(payloads[index].body, Body::Item(_))),
            forked: bodies_differ(&heads.iter().map(|&i| &payloads[i]).collect::<Vec<_>>())?,
        });
    }
    Ok(entries)
}

/// Whether the heads hold different canonical bodies. Fewer than two heads, or equal bodies, is not a fork (ADR 0012).
fn bodies_differ(heads: &[&Payload]) -> Result<bool, VaultError> {
    let Some((first, rest)) = heads.split_first() else {
        return Ok(false);
    };
    let reference = body_bytes(first)?;
    for payload in rest {
        if body_bytes(payload)?.as_slice() != reference.as_slice() {
            return Ok(true);
        }
    }
    Ok(false)
}

/// A record's parents are its own item's records, never the record itself, sorted and without repeats.
pub(super) fn parents_are_well_formed(payload: &Payload, own: &HashSet<RecordId>) -> bool {
    payload
        .parents
        .iter()
        .all(|parent| own.contains(parent) && *parent != payload.record_id)
        && payload.parents.windows(2).all(|pair| pair[0].0 < pair[1].0)
}
