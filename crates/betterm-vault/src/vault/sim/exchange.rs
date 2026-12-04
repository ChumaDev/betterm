//! The deliveries of the simulation and the exchange to a fixed point. A delivery takes a few records at random, may
//! withhold or duplicate them, and offers the Pending ones again later. The exchange moves every record a device lacks,
//! in batches, as the folder backend does (ADR 0011, D15). Test code only.

use std::fs;

use super::devices::{Pending, text};
use super::generator::shuffle;
use super::harness::{DEVICES, DUPLICATE_PERCENT, MAX_ROUNDS, Sim, WITHHOLD_PERCENT};
use crate::vault::*;

impl Sim<'_> {
    /// One delivery to a device that has work: one to three records, taken at random. Some are withheld, some are
    /// delivered twice, and the records that come back Pending wait for their parents and are offered again.
    pub(super) fn deliver(&mut self) -> Result<(), VaultError> {
        let start = self.rng.below(DEVICES);
        let Some(to) = (0..DEVICES)
            .map(|offset| (start + offset) % DEVICES)
            .find(|&to| self.transport.has_work(to))
        else {
            return Ok(());
        };
        let size = 1 + self.rng.below(3);
        let mut batch: Vec<Pending> = Vec::with_capacity(size);
        for _ in 0..size {
            let Some(pending) = self.transport.take(&mut self.rng, to) else {
                break;
            };
            if self.rng.chance(WITHHOLD_PERCENT) {
                self.coverage.withheld += 1;
                continue;
            }
            if self.rng.chance(DUPLICATE_PERCENT) {
                self.coverage.duplicated += 1;
                self.transport.enqueue(to, pending.clone());
            }
            batch.push(pending);
        }
        if batch.is_empty() {
            return Ok(());
        }
        self.coverage.deliveries += batch.len();
        let bytes: Vec<&[u8]> = batch
            .iter()
            .map(|pending| pending.bytes.as_slice())
            .collect();
        let outcomes = self.devices[to].vault.accept_records(&bytes)?;
        for (pending, outcome) in batch.into_iter().zip(outcomes) {
            match outcome? {
                AcceptOutcome::Accepted => self.coverage.accepted += 1,
                AcceptOutcome::Identical => self.coverage.identical += 1,
                AcceptOutcome::Pending => {
                    self.coverage.pending += 1;
                    self.transport.enqueue(to, pending);
                }
            }
        }
        Ok(())
    }

    /// Offers every record a device holds and has not offered yet to the other devices.
    pub(super) fn announce(&mut self) -> Result<(), VaultError> {
        for from in 0..DEVICES {
            for pending in self.devices[from].take_announcements()? {
                for to in (0..DEVICES).filter(|&to| to != from) {
                    self.transport.enqueue(to, pending.clone());
                }
            }
        }
        Ok(())
    }

    /// Every device takes the records it lacks from the others, in random order, in one batch per device and round,
    /// until a round accepts nothing and writes nothing. Returns the number of rounds the fixed point took.
    pub(super) fn exchange_to_fixed_point(&mut self) -> Result<usize, String> {
        for round in 1..=MAX_ROUNDS {
            let before = self.record_counts();
            let mut accepted = 0;
            for to in 0..DEVICES {
                let held = self.devices[to].held();
                let mut batch: Vec<Vec<u8>> = Vec::new();
                for from in (0..DEVICES).filter(|&from| from != to) {
                    let pairs = self.devices[from].vault.record_bytes().map_err(text)?;
                    batch.extend(
                        pairs
                            .into_iter()
                            .filter(|(record, _)| !held.contains(record))
                            .map(|(_, bytes)| bytes),
                    );
                }
                shuffle(&mut self.rng, &mut batch);
                if batch.is_empty() {
                    continue;
                }
                let refs: Vec<&[u8]> = batch.iter().map(Vec::as_slice).collect();
                for outcome in self.devices[to].vault.accept_records(&refs).map_err(text)? {
                    if matches!(outcome.map_err(text)?, AcceptOutcome::Accepted) {
                        accepted += 1;
                    }
                }
            }
            if accepted == 0 && self.record_counts() == before {
                return Ok(round);
            }
        }
        Err(format!("no fixed point after {MAX_ROUNDS} rounds"))
    }

    /// After the random steps: the devices exchange, and then one open fork is closed at a time, with an exchange after
    /// each. The last resolution of each item then has no record outside its history, so its invariant is checked.
    pub(super) fn quiesce(&mut self) -> Result<(), String> {
        for _ in 0..MAX_ROUNDS {
            self.exchange_to_fixed_point()?;
            let open = self.devices.iter().enumerate().find_map(|(index, device)| {
                device
                    .vault
                    .forked_items()
                    .first()
                    .map(|forked| (index, forked.item_id))
            });
            let Some((device, item)) = open else {
                return Ok(());
            };
            self.resolve_item(device, item).map_err(text)?;
        }
        Err(format!(
            "forks did not close within {MAX_ROUNDS} resolutions"
        ))
    }

    /// A second pull of every record changes nothing: each record is Identical, and no file is written.
    pub(super) fn check_idempotent_pull(&mut self) -> Result<(), String> {
        let pairs = self.devices[0].vault.record_bytes().map_err(text)?;
        let all: Vec<Vec<u8>> = pairs.into_iter().map(|(_, bytes)| bytes).collect();
        let refs: Vec<&[u8]> = all.iter().map(Vec::as_slice).collect();
        for (index, device) in self.devices.iter_mut().enumerate() {
            let before = fs::read(&device.path).map_err(|error| format!("{error:?}"))?;
            let outcomes = device.vault.accept_records(&refs).map_err(text)?;
            if outcomes
                .iter()
                .any(|outcome| !matches!(outcome, Ok(AcceptOutcome::Identical)))
            {
                return Err(format!(
                    "device {index}: a record it holds is not identical on a second pull"
                ));
            }
            let after = fs::read(&device.path).map_err(|error| format!("{error:?}"))?;
            if before != after {
                return Err(format!(
                    "device {index}: a pull that changes nothing rewrote its file"
                ));
            }
        }
        Ok(())
    }
}
