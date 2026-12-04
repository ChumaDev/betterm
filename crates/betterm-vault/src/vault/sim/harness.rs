//! The run of one case: its devices, its transport, its coverage, and the step that makes one random move. Test code only.

use std::any::Any;
use std::panic::{AssertUnwindSafe, catch_unwind};

use super::check::{Checked, check_fixed_point};
use super::devices::{Ack, Device, Transport, new_device, text};
use super::generator::Rng;
use crate::ItemId;
use crate::vault::tests::TestDir;
use crate::vault::*;

pub(super) const DEFAULT_CASES: u64 = 16;
pub(super) const FIRST_SEED: u64 = 1;
pub(super) const DEVICES: usize = 3;
pub(super) const ITEMS: usize = 3;
pub(super) const STEPS: usize = 160;
pub(super) const MAX_ROUNDS: usize = 64;
pub(super) const WRITERS: [u8; DEVICES] = [0x11, 0x22, 0x33];
pub(super) const ITEM_IDS: [ItemId; ITEMS] =
    [ItemId([0xA1; 16]), ItemId([0xA2; 16]), ItemId([0xA3; 16])];
pub(super) const WITHHOLD_PERCENT: u64 = 15;
pub(super) const DUPLICATE_PERCENT: u64 = 15;
pub(super) const CANONICAL_PERCENT: u64 = 30;
/// Runs with at least this many cases must exercise every feature, so that the invariants are not checked vacuously.
pub(super) const COVERAGE_CASES: u64 = 8;

/// What the runs exercised. The totals are printed when the test runs with `--nocapture`.
#[derive(Default, Debug)]
pub(super) struct Coverage {
    pub(super) puts: usize,
    pub(super) removes: usize,
    pub(super) resolves: usize,
    pub(super) refused: usize,
    pub(super) deliveries: usize,
    pub(super) accepted: usize,
    pub(super) identical: usize,
    pub(super) pending: usize,
    pub(super) withheld: usize,
    pub(super) duplicated: usize,
    pub(super) fork_steps: usize,
    pub(super) rounds: usize,
    pub(super) puts_checked: usize,
    pub(super) removals_checked: usize,
    pub(super) resolutions_checked: usize,
    pub(super) equal_heads: usize,
}

impl Coverage {
    fn add_checked(&mut self, checked: Checked) {
        self.puts_checked += checked.puts;
        self.removals_checked += checked.removals;
        self.resolutions_checked += checked.resolutions;
        self.equal_heads += checked.equal_heads;
    }

    pub(super) fn assert_exercised(&self) {
        let features = [
            ("withheld deliveries", self.withheld),
            ("duplicated deliveries", self.duplicated),
            ("pending deliveries", self.pending),
            ("items with equal heads", self.equal_heads),
            ("steps with a fork", self.fork_steps),
            ("resolutions", self.resolves),
            ("removals checked", self.removals_checked),
            ("resolutions checked", self.resolutions_checked),
            ("puts checked", self.puts_checked),
        ];
        for (name, count) in features {
            assert!(count > 0, "the runs never exercised: {name}");
        }
    }
}

/// One run of one seed: the devices, their transport, and what they have acknowledged so far. The counts go to the
/// coverage of the whole test.
pub(super) struct Sim<'a> {
    pub(super) rng: Rng,
    pub(super) devices: Vec<Device>,
    pub(super) transport: Transport,
    pub(super) acks: Vec<Ack>,
    pub(super) coverage: &'a mut Coverage,
}

impl<'a> Sim<'a> {
    fn new(
        seed: u64,
        template: &Vault,
        dir: &TestDir,
        coverage: &'a mut Coverage,
    ) -> Result<Self, VaultError> {
        let devices = (0..DEVICES)
            .map(|index| {
                let path = dir.other_path(&format!("device-{index}.bmv"));
                new_device(template, path, WRITERS[index])
            })
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Self {
            rng: Rng::new(seed),
            devices,
            transport: Transport::new(DEVICES),
            acks: Vec::new(),
            coverage,
        })
    }

    /// One random step: an edit on a device, or one delivery. The records the step wrote are offered to the others.
    fn step(&mut self) -> Result<(), VaultError> {
        let device = self.rng.below(DEVICES);
        match self.rng.below(100) {
            0..30 => self.put(device)?,
            30..45 => self.remove(device)?,
            45..60 => self.resolve(device)?,
            _ => self.deliver()?,
        }
        if self
            .devices
            .iter()
            .any(|device| !device.vault.forked_items().is_empty())
        {
            self.coverage.fork_steps += 1;
        }
        self.announce()
    }

    pub(super) fn record_counts(&self) -> Vec<usize> {
        self.devices
            .iter()
            .map(|device| device.vault.records.len())
            .collect()
    }
}

/// One case: the random steps, the quiesce, the exchange to the fixed point, and the checks there.
pub(super) fn run_case(seed: u64, template: &Vault, coverage: &mut Coverage) -> Result<(), String> {
    let dir = TestDir::new(&format!("sim-{seed}"));
    let mut sim = Sim::new(seed, template, &dir, coverage).map_err(text)?;
    for _ in 0..STEPS {
        sim.step().map_err(text)?;
    }
    sim.quiesce()?;
    sim.coverage.rounds += sim.exchange_to_fixed_point()?;
    let checked = check_fixed_point(&sim.devices, &sim.acks)?;
    sim.check_idempotent_pull()?;
    sim.coverage.add_checked(checked);
    Ok(())
}

/// One case, where a panic inside it is a failure like an `Err`. The caller names the seed with the failure, so a case
/// that panics reports its seed as a case that returns an error does.
pub(super) fn run_case_reported(
    seed: u64,
    template: &Vault,
    coverage: &mut Coverage,
) -> Result<(), String> {
    reported(|| run_case(seed, template, coverage))
}

/// Runs `case`, and turns a panic in it into the failure text. The panic is caught, not re-raised, so the caller can
/// print the seed of the case with the text.
pub(super) fn reported(case: impl FnOnce() -> Result<(), String>) -> Result<(), String> {
    match catch_unwind(AssertUnwindSafe(case)) {
        Ok(result) => result,
        Err(payload) => Err(format!("panicked: {}", panic_text(payload.as_ref()))),
    }
}

/// The text of a panic payload: the message of a panic that had one, or a note that it had none.
fn panic_text(payload: &(dyn Any + Send)) -> String {
    match (
        payload.downcast_ref::<&str>(),
        payload.downcast_ref::<String>(),
    ) {
        (Some(text), _) => (*text).to_owned(),
        (None, Some(text)) => text.clone(),
        (None, None) => "a panic without text".to_owned(),
    }
}
