//! The records of a device, read for the checks: the parent links, the records that others list, and the body of each
//! record. Test code only.

use std::collections::{HashMap, HashSet};

use betterm_sync::RecordId;

use super::devices::{Device, text};
use super::view::body_text;
use crate::Payload;
use crate::vault::*;

/// The records of one vault, read from the payloads.
pub(super) struct Graph {
    pub(super) parents: HashMap<RecordId, Vec<RecordId>>,
    /// Every record that some record lists as a parent.
    pub(super) listed: HashSet<RecordId>,
    /// The body text of each record: `None` for a deletion.
    pub(super) bodies: HashMap<RecordId, Option<String>>,
}

impl Graph {
    pub(super) fn new(payloads: &[Payload]) -> Self {
        let mut graph = Self {
            parents: HashMap::new(),
            listed: HashSet::new(),
            bodies: HashMap::new(),
        };
        for payload in payloads {
            graph
                .parents
                .insert(payload.record_id, payload.parents.clone());
            graph.listed.extend(payload.parents.iter().copied());
            graph
                .bodies
                .insert(payload.record_id, body_text(&payload.body));
        }
        graph
    }

    /// Every record that `of` descends from, by parent links.
    pub(super) fn ancestors(&self, of: RecordId) -> HashSet<RecordId> {
        let mut seen = HashSet::new();
        let mut stack = vec![of];
        while let Some(record) = stack.pop() {
            for parent in self.parents.get(&record).into_iter().flatten() {
                if seen.insert(*parent) {
                    stack.push(*parent);
                }
            }
        }
        seen
    }
}

/// Every record of a vault, decrypted for the checks.
pub(super) fn open_all(vault: &Vault) -> Result<Vec<Payload>, String> {
    vault
        .records
        .iter()
        .map(|envelope| open_record(&vault.vault_key, &vault.header.vault_id, envelope))
        .collect::<Result<_, _>>()
        .map_err(text)
}

/// The bytes of every record of a device, by record id.
pub(super) fn record_map(device: &Device) -> Result<HashMap<RecordId, Vec<u8>>, String> {
    device
        .vault
        .record_bytes()
        .map(|pairs| pairs.into_iter().collect())
        .map_err(text)
}
