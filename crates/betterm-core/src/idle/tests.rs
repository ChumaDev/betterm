use std::time::{Duration, Instant};

use super::{DEFAULT_AUTO_LOCK, IdleTimer};

const LIMIT: Duration = Duration::from_secs(15 * 60);

#[test]
fn the_default_limit_is_fifteen_minutes() {
    assert_eq!(DEFAULT_AUTO_LOCK, LIMIT);
}

#[test]
fn an_idle_vault_is_not_due_until_the_limit_has_passed() {
    let start = Instant::now();
    let timer = IdleTimer::new(Some(LIMIT), start);
    assert!(!timer.is_due(start));
    assert!(
        !timer.is_due(start + LIMIT),
        "exactly the limit is not yet over it"
    );
    assert!(timer.is_due(start + LIMIT + Duration::from_secs(1)));
}

#[test]
fn activity_restarts_the_count() {
    let start = Instant::now();
    let mut timer = IdleTimer::new(Some(LIMIT), start);
    let later = start + Duration::from_secs(600);
    timer.touch(later);
    assert!(
        !timer.is_due(later + LIMIT),
        "the count started again at the activity"
    );
    assert!(timer.is_due(later + LIMIT + Duration::from_secs(1)));
}

#[test]
fn an_earlier_activity_does_not_move_the_timer_back() {
    let start = Instant::now();
    let mut timer = IdleTimer::new(Some(LIMIT), start + Duration::from_secs(600));
    timer.touch(start);
    assert!(!timer.is_due(start + Duration::from_secs(600) + LIMIT));
    assert!(timer.is_due(start + Duration::from_secs(600) + LIMIT + Duration::from_secs(1)));
}

#[test]
fn with_auto_lock_off_the_vault_is_never_due() {
    let start = Instant::now();
    let timer = IdleTimer::new(None, start);
    assert!(!timer.is_due(start + Duration::from_secs(7 * 24 * 60 * 60)));
}
