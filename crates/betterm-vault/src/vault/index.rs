//! Opening a record and building the index: the heads of each item, and the checks on parents (ADR 0007).

use super::*;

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
/// Each item must have exactly one head: a record that no other record of the same item lists as a
/// parent. Every parent must be a record of the same item, listed once and in byte order. A file that
/// breaks any of these rules is an integrity error (ADR 0007, Record format and Forks and resolution).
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
        let [head] = heads.as_slice() else {
            return Err(VaultError::Integrity);
        };
        let head_payload = &payloads[*head];
        entries.push(Entry {
            item_id,
            item_type,
            head: head_payload.record_id,
            head_index: *head,
            revision: head_payload.revision,
            live: matches!(head_payload.body, Body::Item(_)),
        });
    }
    Ok(entries)
}

/// A record's parents are its own item's records, never the record itself, sorted and without repeats.
pub(super) fn parents_are_well_formed(payload: &Payload, own: &HashSet<RecordId>) -> bool {
    payload
        .parents
        .iter()
        .all(|parent| own.contains(parent) && *parent != payload.record_id)
        && payload.parents.windows(2).all(|pair| pair[0].0 < pair[1].0)
}
