//! The environment of the simulation: the case count, the one seed that replays a case, and the text of a failure. Test
//! code only.
//!
//! `BETTERM_SIM_CASES` is a positive whole number: the count of the seeds `1..=cases`. `BETTERM_SIM_SEED` is a whole
//! number from 0 to 2^64 - 1, and it runs that one seed alone. Zero is a seed like any other: the generator takes every
//! value, so zero is accepted and not reported as absent. A value that does not parse panics in both variables, so a
//! typo never runs a different case from the one asked for.

use std::env::VarError;

use super::harness::{DEFAULT_CASES, FIRST_SEED};

/// The case count from the environment value. A value that is not a positive whole number panics, so a typo never runs
/// the default count by mistake.
pub(super) fn case_count(value: Result<String, VarError>) -> u64 {
    match value {
        Ok(text) => match text.parse::<u64>() {
            Ok(count) if count > 0 => count,
            _ => panic!("BETTERM_SIM_CASES must be a positive whole number, got {text:?}"),
        },
        Err(VarError::NotPresent) => DEFAULT_CASES,
        Err(VarError::NotUnicode(_)) => {
            panic!("BETTERM_SIM_CASES must be a positive whole number")
        }
    }
}

/// The seed to replay from the environment value, or `None` when it is absent. A value that is not a whole number from
/// 0 to 2^64 - 1 panics. Only ASCII digits are accepted, because `parse` alone also takes a leading `+`.
pub(super) fn replay_seed(value: Result<String, VarError>) -> Option<u64> {
    match value {
        Ok(text) => match text.parse::<u64>() {
            Ok(seed) if text.bytes().all(|byte| byte.is_ascii_digit()) => Some(seed),
            _ => panic!(
                "BETTERM_SIM_SEED must be a whole number from 0 to 18446744073709551615, got {text:?}"
            ),
        },
        Err(VarError::NotPresent) => None,
        Err(VarError::NotUnicode(_)) => {
            panic!("BETTERM_SIM_SEED must be a whole number from 0 to 18446744073709551615")
        }
    }
}

/// The seeds of this run: the replayed seed alone when there is one, and otherwise the seeds `1..=cases`. A replayed
/// seed makes the case count unused, so the coverage of the whole run is not asserted for it.
pub(super) fn seeds_to_run(cases: u64, replay: Option<u64>) -> Vec<u64> {
    match replay {
        Some(seed) => vec![seed],
        None => (0..cases).map(|case| FIRST_SEED + case).collect(),
    }
}

/// The failure of a case: its seed, the failure, and the variable that replays the seed alone.
pub(super) fn failure_text(seed: u64, message: &str) -> String {
    format!("seed {seed}: {message}\nreplay this case alone with BETTERM_SIM_SEED={seed}")
}

#[test]
fn the_case_count_is_a_positive_whole_number_or_the_default() {
    assert_eq!(case_count(Err(VarError::NotPresent)), DEFAULT_CASES);
    assert_eq!(case_count(Ok("5".to_owned())), 5);
    for bad in ["", "0", "-3", "1.5", "twelve", " 4"] {
        let refused = std::panic::catch_unwind(|| case_count(Ok(bad.to_owned())));
        assert!(refused.is_err(), "the value {bad:?} must fail");
    }
}

#[test]
fn the_replay_seed_is_a_whole_number_from_zero_up_or_absent() {
    assert_eq!(replay_seed(Err(VarError::NotPresent)), None);
    assert_eq!(replay_seed(Ok("0".to_owned())), Some(0));
    assert_eq!(replay_seed(Ok("42".to_owned())), Some(42));
    assert_eq!(
        replay_seed(Ok("18446744073709551615".to_owned())),
        Some(u64::MAX)
    );
    for bad in [
        "",
        "-1",
        "+4",
        " 4",
        "4 ",
        "1.5",
        "0x10",
        "twelve",
        "18446744073709551616",
    ] {
        let refused = std::panic::catch_unwind(|| replay_seed(Ok(bad.to_owned())));
        assert!(refused.is_err(), "the value {bad:?} must fail");
    }
}

#[test]
fn a_replayed_seed_runs_alone_and_otherwise_the_first_cases_run() {
    assert_eq!(seeds_to_run(3, Some(0)), vec![0]);
    assert_eq!(seeds_to_run(3, Some(9)), vec![9]);
    assert_eq!(seeds_to_run(3, None), vec![1, 2, 3]);
}

#[test]
fn a_failure_names_its_seed_and_the_variable_that_replays_it() {
    let text = failure_text(7, "device 2 lost an acknowledged edit");
    assert!(text.starts_with("seed 7: device 2 lost an acknowledged edit"));
    assert!(text.ends_with("BETTERM_SIM_SEED=7"), "{text}");
}
