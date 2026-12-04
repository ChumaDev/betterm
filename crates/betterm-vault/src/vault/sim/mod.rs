//! Multi-device simulation of the local vault (ARCHITECTURE section 11; CLAUDE.md rule 3). Test code only.
//!
//! `generator` holds the seeded generator and the host bodies. `devices` holds the devices, their files, the deliveries
//! waiting for each device, and the operations the vault acknowledged. `view` is what a device shows for an item, and
//! `graph` reads the records for the checks. `check` holds the invariants, with the puts and the resolutions in its
//! submodules. `harness` runs one case, `ops` makes the random edits, and `exchange` makes the deliveries and the
//! exchange to a fixed point. `env` reads the case count and the replayed seed. `scenarios` holds the seeded test, and
//! `fork_gap` the deterministic tests of the fork review gap.

mod check;
mod devices;
mod env;
mod exchange;
mod fork_gap;
mod generator;
mod graph;
mod harness;
mod ops;
mod scenarios;
mod view;
