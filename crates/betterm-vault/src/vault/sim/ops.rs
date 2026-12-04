//! The random edits of the simulation: put, remove, and the resolution of a fork. Each acknowledged edit is recorded with
//! the record it wrote. Test code only.

use super::devices::{Ack, Kind};
use super::generator::{canonical_host, random_host};
use super::harness::{CANONICAL_PERCENT, ITEM_IDS, ITEMS, Sim};
use crate::ItemId;
use crate::vault::*;

impl Sim<'_> {
    pub(super) fn put(&mut self, device: usize) -> Result<(), VaultError> {
        let item = ITEM_IDS[self.rng.below(ITEMS)];
        let host = if self.rng.chance(CANONICAL_PERCENT) {
            canonical_host(item)
        } else {
            random_host(&mut self.rng, item)
        };
        match self.devices[device].vault.put_host(host) {
            Ok(_) => {
                self.coverage.puts += 1;
                self.acknowledge(Kind::Put, device, item, Vec::new(), None)
            }
            Err(VaultError::Fork) => {
                self.coverage.refused += 1;
                Ok(())
            }
            Err(error) => Err(error),
        }
    }

    pub(super) fn remove(&mut self, device: usize) -> Result<(), VaultError> {
        let live: Vec<ItemId> = self.devices[device]
            .vault
            .entries
            .iter()
            .filter(|entry| entry.live && !entry.forked)
            .map(|entry| entry.item_id)
            .collect();
        if live.is_empty() {
            return Ok(());
        }
        let item = live[self.rng.below(live.len())];
        match self.devices[device].vault.remove_host(item) {
            Ok(()) => {
                self.coverage.removes += 1;
                self.acknowledge(Kind::Remove, device, item, Vec::new(), None)
            }
            Err(VaultError::Fork | VaultError::NotFound) => {
                self.coverage.refused += 1;
                Ok(())
            }
            Err(error) => Err(error),
        }
    }

    /// Closes a fork on `device`, if it holds one, with the body of one of the heads it shows.
    pub(super) fn resolve(&mut self, device: usize) -> Result<(), VaultError> {
        let forked: Vec<ItemId> = self.devices[device]
            .vault
            .forked_items()
            .into_iter()
            .map(|forked| forked.item_id)
            .collect();
        if forked.is_empty() {
            return Ok(());
        }
        let item = forked[self.rng.below(forked.len())];
        self.resolve_item(device, item)
    }

    /// Closes the fork of `item` on `device` with the body of one of the heads the device shows.
    pub(super) fn resolve_item(&mut self, device: usize, item: ItemId) -> Result<(), VaultError> {
        // The heads are ordered by their place in the file, not by their ids: the ids are random, and the order must not
        // change the schedule of a seed.
        let vault = &self.devices[device].vault;
        let mut shown: Vec<RecordId> = vault
            .fork_heads(item)?
            .into_iter()
            .map(|head| head.record_id)
            .collect();
        shown.sort_by_key(|id| {
            vault
                .records
                .iter()
                .position(|record| record.record_id == *id)
        });
        let chosen = shown[self.rng.below(shown.len())];
        self.devices[device]
            .vault
            .resolve_fork(item, &shown, chosen)?;
        self.coverage.resolves += 1;
        self.acknowledge(Kind::Resolve, device, item, shown, Some(chosen))
    }

    /// Records an acknowledged operation: the record it wrote is the last record of the device's file.
    pub(super) fn acknowledge(
        &mut self,
        kind: Kind,
        device: usize,
        item: ItemId,
        seen_heads: Vec<RecordId>,
        chosen: Option<RecordId>,
    ) -> Result<(), VaultError> {
        let record = self.devices[device]
            .vault
            .records
            .last()
            .map(|envelope| envelope.record_id)
            .ok_or(VaultError::Format)?;
        self.acks.push(Ack {
            kind,
            item,
            record,
            seen_heads,
            chosen,
        });
        Ok(())
    }
}
