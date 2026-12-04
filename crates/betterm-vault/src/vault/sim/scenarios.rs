//! The seeded test of the multi-device simulation, over the case count or over the one seed of `BETTERM_SIM_SEED`, and the
//! report of a case that panics. The deterministic fork review gap tests are in `fork_gap`. Test code only.

use super::env::{case_count, failure_text, replay_seed, seeds_to_run};
use super::harness::{COVERAGE_CASES, Coverage, reported, run_case_reported};
use crate::vault::tests::{PASSWORD, TestDir, floor, secret};
use crate::vault::*;

#[test]
fn three_devices_on_a_reordering_duplicating_lossy_transport_converge_and_keep_every_edit() {
    let cases = case_count(std::env::var("BETTERM_SIM_CASES"));
    let replay = replay_seed(std::env::var("BETTERM_SIM_SEED"));
    let seeds = seeds_to_run(cases, replay);
    let dir = TestDir::new("sim-template");
    let (template, _code) = Vault::create_with_kdf(&dir.vault_path(), secret(PASSWORD), floor())
        .expect("create the template vault");
    let mut coverage = Coverage::default();
    for seed in seeds.iter().copied() {
        if let Err(message) = run_case_reported(seed, &template, &mut coverage) {
            panic!("{}", failure_text(seed, &message));
        }
    }
    eprintln!("simulation over {} cases: {coverage:?}", seeds.len());
    if replay.is_none() && cases >= COVERAGE_CASES {
        coverage.assert_exercised();
    }
}

#[test]
fn a_case_that_panics_is_a_failure_that_carries_the_panic_text() {
    let refused =
        reported(|| -> Result<(), String> { panic!("the check at the fixed point failed") });
    assert_eq!(
        refused,
        Err("panicked: the check at the fixed point failed".to_owned())
    );
    assert_eq!(reported(|| Ok(())), Ok(()));
    assert_eq!(
        reported(|| Err("device 1 lost an edit".to_owned())),
        Err("device 1 lost an edit".to_owned())
    );
}
