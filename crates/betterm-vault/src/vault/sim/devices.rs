//! The devices of the simulation: one file each, the deliveries that wait for each device, and the operations the vault
//! acknowledged. Test code only.

use std::collections::HashSet;
use std::path::PathBuf;

use betterm_sync::{RecordId, WriterId};

use super::generator::Rng;
use crate::vault::tests::load_bytes;
use crate::vault::*;

/// The kinds of acknowledged operation. Each one writes one record on the device that made it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Put,
    Remove,
    Resolve,
}

/// One operation the vault acknowledged with `Ok`, and the record it wrote.
pub(super) struct Ack {
    pub(super) kind: Kind,
    pub(super) item: ItemId,
    pub(super) record: RecordId,
    /// For a resolution: the heads the device was shown, which are its parents. Empty otherwise.
    pub(super) seen_heads: Vec<RecordId>,
    /// For a resolution: the head whose body was chosen. `None` otherwise.
    pub(super) chosen: Option<RecordId>,
}

/// One record in flight: the bytes the vault accepts.
#[derive(Clone)]
pub(super) struct Pending {
    pub(super) bytes: Vec<u8>,
}

/// The deliveries waiting for each device. A delivery is taken at random, so the records arrive out of order.
pub(super) struct Transport {
    pools: Vec<Vec<Pending>>,
}

impl Transport {
    pub(super) fn new(devices: usize) -> Self {
        Self {
            pools: (0..devices).map(|_| Vec::new()).collect(),
        }
    }

    pub(super) fn enqueue(&mut self, to: usize, pending: Pending) {
        self.pools[to].push(pending);
    }

    pub(super) fn has_work(&self, to: usize) -> bool {
        !self.pools[to].is_empty()
    }

    /// Takes one waiting delivery for `to` at random, or `None` when there is none.
    pub(super) fn take(&mut self, rng: &mut Rng, to: usize) -> Option<Pending> {
        let pool = &mut self.pools[to];
        if pool.is_empty() {
            return None;
        }
        let index = rng.below(pool.len());
        Some(pool.swap_remove(index))
    }
}

/// One device: its own file, and the vault that the file holds. `announced` is the set of records the device has
/// already offered to the others.
pub(super) struct Device {
    pub(super) path: PathBuf,
    pub(super) vault: Vault,
    announced: HashSet<RecordId>,
}

impl Device {
    /// The records this device holds that it has not offered yet, as deliveries for the others.
    pub(super) fn take_announcements(&mut self) -> Result<Vec<Pending>, VaultError> {
        let mut out = Vec::new();
        for (record, bytes) in self.vault.record_bytes()? {
            if self.announced.insert(record) {
                out.push(Pending { bytes });
            }
        }
        Ok(out)
    }

    /// The ids of the records this device holds.
    pub(super) fn held(&self) -> HashSet<RecordId> {
        self.vault
            .records
            .iter()
            .map(|record| record.record_id)
            .collect()
    }

    /// The heads of `item` as this device's index holds them, or `None` when the device has no record of it.
    pub(super) fn heads_of(&self, item: ItemId) -> Option<&[RecordId]> {
        self.vault
            .entries
            .iter()
            .find(|entry| entry.item_id == item)
            .map(|entry| entry.heads.as_slice())
    }

    /// Whether the index marks `item` as forked on this device.
    pub(super) fn is_forked(&self, item: ItemId) -> bool {
        self.vault
            .entries
            .iter()
            .any(|entry| entry.item_id == item && entry.forked)
    }
}

/// A device's file: the header of `template` with the writer of this device and no records. The file is written to
/// `path`, and the vault is loaded under the Vault Key of the template. No Argon2id run is needed for it.
pub(super) fn new_device(
    template: &Vault,
    path: PathBuf,
    writer: u8,
) -> Result<Device, VaultError> {
    let mut header = template.header.clone();
    header.writer = WriterId::from_bytes([writer; 16]);
    seal_header(&template.vault_key, &mut header, 0)?;
    let bytes = file::encode(&header, &[])?;
    file::write_atomic(&path, &bytes)?;
    let vault = load_bytes(&path, &bytes, &template.vault_key)?;
    Ok(Device {
        path,
        vault,
        announced: HashSet::new(),
    })
}

/// A vault error as text for the messages of the simulation. It names the kind of error and nothing of the data.
pub(super) fn text(error: VaultError) -> String {
    format!("{error:?}")
}
