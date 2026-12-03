//! Retry timing for a folder sync that cannot reach the folder (ADR 0007, item 21; ADR 0011, D12). The rule is pure:
//! it takes the outcome of a pass and the retries already spent, and it returns the next step. The timer in
//! `folder_timer` runs it, and the tests here check it without a clock.

use std::time::Duration;

use crate::error::ErrorCode;

/// The retry rule: the first retry waits `first`, each later one doubles, and no wait is longer than `cap`. After
/// `max_retries` retries the timer waits for its idle interval instead.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RetryPolicy {
    pub first: Duration,
    pub cap: Duration,
    pub max_retries: u32,
}

/// The proposed numbers of ADR 0007, item 21: 30 seconds, doubling, capped at one hour. The bound of 12 retries is an
/// implementer decision (ADR 0011, D12).
pub const PROPOSED_RETRY: RetryPolicy = RetryPolicy {
    first: Duration::from_secs(30),
    cap: Duration::from_secs(3600),
    max_retries: 12,
};

impl RetryPolicy {
    /// The wait before retry `retry`, which counts from 1, before jitter. `None` for 0 and for a retry past the bound.
    #[must_use]
    pub fn delay(&self, retry: u32) -> Option<Duration> {
        if retry == 0 || retry > self.max_retries {
            return None;
        }
        let factor = 1u32.checked_shl(retry - 1).unwrap_or(u32::MAX);
        Some(self.first.saturating_mul(factor).min(self.cap))
    }
}

/// Spreads a wait over `[delay / 2, delay]` using `spread`. Devices with other spreads wait different times, so they do
/// not retry in step. The spread is not a secret, so it needs no randomness source.
#[must_use]
pub fn jittered(delay: Duration, spread: u64) -> Duration {
    let half_millis = delay.as_millis() / 2;
    let offset = u128::from(spread) % (half_millis + 1);
    delay - Duration::from_millis(u64::try_from(offset).unwrap_or(0))
}

/// The spread of retry `retry` on a device whose seed is `seed`. The seed comes from the device's writer identifier,
/// which is random per device, so two devices get different spreads.
#[must_use]
pub fn spread_for(seed: u64, retry: u32) -> u64 {
    seed ^ u64::from(retry).wrapping_mul(0x9E37_79B9_7F4A_7C15)
}

/// The step after a pass that succeeded but left a head missing (ADR 0007, item 21). The waits follow the same rule as the
/// retries of an unreachable folder. When the bound is used up, the count starts again after the idle interval. A head that
/// stays missing for 24 hours is reported by the manifest pass (ADR 0011, D14), so the wait itself has no other end.
#[must_use]
pub fn decide_missing(policy: RetryPolicy, retries: u32, seed: u64) -> (Next, u32) {
    let retry = retries.saturating_add(1);
    match policy.delay(retry) {
        Some(delay) => (Next::Retry(jittered(delay, spread_for(seed, retry))), retry),
        None => (Next::Idle, 0),
    }
}

/// What the timer does after a pass.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Next {
    /// Retry the pass after this wait, which already includes the jitter.
    Retry(Duration),
    /// Wait for the idle interval, or for a trigger.
    Idle,
}

/// Decides the next step after a pass. `failure` is the code of the pass's error, or `None` when the pass succeeded.
/// `retries` counts the retries already made in this run of failures. The result is the step and the new count.
///
/// Only an unreachable folder is retried on the backoff. An integrity failure fails closed without a backoff: the next
/// pass runs after the idle interval, so a repaired folder is seen (ADR 0007, Fail closed). A locked vault waits too. When
/// the bound is used up, the count starts again, so the next failure after the idle interval gets the first retry.
#[must_use]
pub fn decide(
    policy: RetryPolicy,
    failure: Option<ErrorCode>,
    retries: u32,
    seed: u64,
) -> (Next, u32) {
    match failure {
        Some(ErrorCode::Unreachable) => {
            let retry = retries.saturating_add(1);
            match policy.delay(retry) {
                Some(delay) => (Next::Retry(jittered(delay, spread_for(seed, retry))), retry),
                None => (Next::Idle, 0),
            }
        }
        _ => (Next::Idle, 0),
    }
}

#[cfg(test)]
mod tests;
