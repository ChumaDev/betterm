//! Sealing and accepting records: each write becomes one record, and the index keeps the heads of every item.

use super::*;

impl Vault {
    pub(super) fn put_item(&mut self, item: Item) -> Result<u64, VaultError> {
        let item_id = item.id();
        let item_type = item.item_type();
        let (parents, revision) = match self
            .entries
            .iter()
            .copied()
            .find(|entry| entry.item_id == item_id)
        {
            Some(existing) if existing.forked => return Err(VaultError::Fork),
            Some(existing) if existing.item_type == item_type => (
                vec![existing.head],
                existing.revision.checked_add(1).ok_or(VaultError::Format)?,
            ),
            Some(_) => return Err(VaultError::AlreadyExists),
            None => (Vec::new(), 1),
        };
        let record_id = RecordId(random_array::<16>()?);
        let payload = Payload {
            record_id,
            item_id,
            item_type,
            parents,
            revision,
            body: Body::Item(item),
        };
        let envelope = self.seal_payload(&payload)?;
        let entry = Entry {
            item_id,
            item_type,
            head: record_id,
            head_index: self.records.len(),
            revision,
            live: true,
            forked: false,
        };
        self.commit(envelope, entry)?;
        Ok(revision)
    }

    pub(super) fn seal_payload(&self, payload: &Payload) -> Result<RecordEnvelope, VaultError> {
        let plaintext = encode_payload(payload)?;
        let aad = record_aad(
            &self.header.vault_id,
            KEY_EPOCH,
            ENVELOPE_VERSION,
            &payload.record_id,
            payload.revision,
        );
        let sealed = aead_seal(&self.vault_key, &aad, plaintext.as_slice())?;
        Ok(RecordEnvelope {
            record_id: payload.record_id,
            revision: payload.revision,
            parents: payload.parents.clone(),
            key_epoch: KEY_EPOCH,
            envelope_version: ENVELOPE_VERSION,
            nonce: sealed.nonce,
            ciphertext: sealed.ciphertext,
        })
    }

    /// Writes the file with the new record appended. The in-memory state changes only after the write
    /// succeeds.
    pub(super) fn commit(
        &mut self,
        envelope: RecordEnvelope,
        entry: Entry,
    ) -> Result<(), VaultError> {
        let mut header = self.header.clone();
        let bytes = {
            let mut records: Vec<&RecordEnvelope> = self.records.iter().collect();
            records.push(&envelope);
            seal_header(&self.vault_key, &mut header, records.len())?;
            file::encode(&header, &records)?
        };
        file::write_atomic(&self.path, &bytes)?;
        self.header = header;
        self.records.push(envelope);
        match self
            .entries
            .iter()
            .position(|existing| existing.item_id == entry.item_id)
        {
            Some(index) => self.entries[index] = entry,
            None => self.entries.push(entry),
        }
        Ok(())
    }

    pub(super) fn live_entry(&self, id: ItemId, item_type: ItemType) -> Result<Entry, VaultError> {
        let entry = self
            .live_entries(item_type)
            .into_iter()
            .find(|entry| entry.item_id == id)
            .ok_or(VaultError::NotFound)?;
        if entry.forked {
            return Err(VaultError::Fork);
        }
        Ok(entry)
    }

    pub(super) fn live_entries(&self, item_type: ItemType) -> Vec<Entry> {
        self.entries
            .iter()
            .copied()
            .filter(|entry| entry.live && entry.item_type == item_type)
            .collect()
    }

    pub(super) fn decode_head(&self, entry: &Entry) -> Result<Payload, VaultError> {
        if entry.forked {
            return Err(VaultError::Fork);
        }
        let envelope = self
            .records
            .get(entry.head_index)
            .ok_or(VaultError::Format)?;
        if envelope.record_id != entry.head {
            return Err(VaultError::Format);
        }
        open_record(&self.vault_key, &self.header.vault_id, envelope)
    }
}
