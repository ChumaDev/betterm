//! Tests of the retry rule (ADR 0007, item 21; ADR 0011, D12). No clock is involved.

use std::time::Duration;

use super::*;

#[test]
fn the_proposed_delays_double_from_thirty_seconds_and_stop_at_the_cap() {
    let delays: Vec<u64> = (1..=PROPOSED_RETRY.max_retries)
        .map(|retry| {
            PROPOSED_RETRY
                .delay(retry)
                .expect("within the bound")
                .as_secs()
        })
        .collect();
    assert_eq!(
        delays,
        vec![
            30, 60, 120, 240, 480, 960, 1920, 3600, 3600, 3600, 3600, 3600
        ]
    );
    assert_eq!(PROPOSED_RETRY.delay(0), None);
    assert_eq!(PROPOSED_RETRY.delay(PROPOSED_RETRY.max_retries + 1), None);
}

#[test]
fn a_huge_bound_and_retry_count_do_not_overflow() {
    let policy = RetryPolicy {
        first: Duration::from_secs(30),
        cap: Duration::from_secs(3600),
        max_retries: u32::MAX,
    };
    assert_eq!(policy.delay(u32::MAX), Some(Duration::from_secs(3600)));
}

#[test]
fn jitter_stays_between_half_of_the_delay_and_the_whole_delay() {
    let delay = Duration::from_secs(60);
    for spread in [0u64, 1, 29_999, 30_000, 30_001, u64::MAX, 0xDEAD_BEEF] {
        let waited = jittered(delay, spread);
        assert!(
            waited >= Duration::from_secs(30) && waited <= delay,
            "spread {spread} waited {waited:?}"
        );
    }
    assert_eq!(jittered(Duration::ZERO, 12_345), Duration::ZERO);
}

#[test]
fn two_devices_with_other_seeds_do_not_wait_the_same_time() {
    let delay = Duration::from_secs(3600);
    assert_ne!(
        jittered(delay, spread_for(1, 3)),
        jittered(delay, spread_for(2, 3))
    );
}

#[test]
fn an_unreachable_folder_is_retried_with_a_jittered_wait_and_then_idles() {
    let (step, retries) = decide(PROPOSED_RETRY, Some(ErrorCode::Unreachable), 0, 7);
    assert_eq!(retries, 1);
    let Next::Retry(wait) = step else {
        panic!("the first failure is retried")
    };
    assert!(wait >= Duration::from_secs(15) && wait <= Duration::from_secs(30));

    let (step, retries) = decide(
        PROPOSED_RETRY,
        Some(ErrorCode::Unreachable),
        PROPOSED_RETRY.max_retries,
        7,
    );
    assert_eq!((step, retries), (Next::Idle, 0));
}

#[test]
fn success_and_every_other_failure_end_the_run_of_retries() {
    assert_eq!(decide(PROPOSED_RETRY, None, 5, 7), (Next::Idle, 0));
    assert_eq!(
        decide(PROPOSED_RETRY, Some(ErrorCode::VaultIntegrity), 5, 7),
        (Next::Idle, 0)
    );
    assert_eq!(
        decide(PROPOSED_RETRY, Some(ErrorCode::VaultLocked), 5, 7),
        (Next::Idle, 0)
    );
}
