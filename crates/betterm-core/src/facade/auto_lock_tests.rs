//! Auto-lock in the facade (docs/DESIGN.md section 5.15): when the rule fires, what it locks, and what it leaves alone.
//! The rule itself is tested with a fake clock in `idle`. These tests use the facade with a real vault in a scratch
//! folder, and they pass the time in, so they do not wait for 15 minutes.

use std::time::{Duration, Instant};

use betterm_secret::SecretString;

use super::Betterm;
use crate::idle::DEFAULT_AUTO_LOCK;
use crate::ssh_import::tests::Scratch;
use crate::vault::{VaultStatus, test_kdf};

const PASSWORD: &str = "auto-lock-test-password";

/// A Betterm with a new vault in `scratch`, created and open.
fn unlocked(scratch: &Scratch) -> Betterm {
    let betterm = Betterm::with_test_vault(scratch.path().join("vault.betterm"), test_kdf());
    betterm
        .create_vault(SecretString::new(PASSWORD.to_owned()))
        .expect("the vault is created");
    betterm
}

#[tokio::test]
async fn a_vault_that_was_just_opened_is_not_auto_locked() {
    let scratch = Scratch::new("auto-lock-fresh");
    let betterm = unlocked(&scratch);
    assert!(!betterm.auto_lock_at(Instant::now()).await);
    assert_eq!(betterm.vault_status(), VaultStatus::Unlocked);
}

#[tokio::test]
async fn an_idle_unlocked_vault_locks_once_the_limit_has_passed() {
    let scratch = Scratch::new("auto-lock-idle");
    let betterm = unlocked(&scratch);
    let later = Instant::now() + DEFAULT_AUTO_LOCK + Duration::from_secs(1);
    assert!(betterm.auto_lock_at(later).await);
    assert_eq!(betterm.vault_status(), VaultStatus::Locked);
}

#[tokio::test]
async fn activity_before_the_limit_keeps_the_vault_open() {
    let scratch = Scratch::new("auto-lock-active");
    let betterm = unlocked(&scratch);
    betterm.report_activity();
    let almost = Instant::now() + DEFAULT_AUTO_LOCK - Duration::from_secs(1);
    assert!(!betterm.auto_lock_at(almost).await);
    assert_eq!(betterm.vault_status(), VaultStatus::Unlocked);
}

#[tokio::test]
async fn a_vault_that_is_already_locked_is_not_locked_again() {
    let scratch = Scratch::new("auto-lock-locked");
    let betterm = unlocked(&scratch);
    betterm.lock_vault();
    let later = Instant::now() + DEFAULT_AUTO_LOCK + Duration::from_secs(60);
    assert!(
        !betterm.auto_lock_at(later).await,
        "nothing to lock, so nothing is reported"
    );
    assert_eq!(betterm.vault_status(), VaultStatus::Locked);
}

#[tokio::test]
async fn an_auto_lock_with_no_open_sessions_still_locks() {
    let scratch = Scratch::new("auto-lock-no-sessions");
    let betterm = unlocked(&scratch);
    let later = Instant::now() + DEFAULT_AUTO_LOCK + Duration::from_secs(1);
    assert!(betterm.auto_lock_at(later).await);
    assert!(
        !betterm.auto_lock_at(later).await,
        "the second check finds it locked"
    );
}

#[tokio::test]
async fn a_manual_lock_locks_the_vault_with_no_sessions_open() {
    let scratch = Scratch::new("manual-lock");
    let betterm = unlocked(&scratch);
    betterm.lock_closing_sessions().await;
    assert_eq!(betterm.vault_status(), VaultStatus::Locked);
}

#[tokio::test]
async fn an_unlock_after_a_long_lock_starts_the_idle_count_again() {
    let scratch = Scratch::new("auto-lock-unlock-after-lock");
    let betterm = unlocked(&scratch);
    betterm.lock_vault();
    let unlocked_at = Instant::now() + DEFAULT_AUTO_LOCK + Duration::from_secs(600);
    betterm
        .unlock_vault_at(SecretString::new(PASSWORD.to_owned()), unlocked_at)
        .expect("the vault unlocks");
    let minute_later = unlocked_at + Duration::from_secs(60);
    assert!(
        !betterm.auto_lock_at(minute_later).await,
        "a vault unlocked after a long lock is not locked again a minute later"
    );
    assert_eq!(betterm.vault_status(), VaultStatus::Unlocked);
}

#[tokio::test]
async fn a_vault_created_long_after_launch_starts_the_idle_count_again() {
    let scratch = Scratch::new("auto-lock-create-late");
    let betterm = Betterm::with_test_vault(scratch.path().join("vault.betterm"), test_kdf());
    let created_at = Instant::now() + DEFAULT_AUTO_LOCK + Duration::from_secs(600);
    betterm
        .create_vault_at(SecretString::new(PASSWORD.to_owned()), created_at)
        .expect("the vault is created");
    let minute_later = created_at + Duration::from_secs(60);
    assert!(
        !betterm.auto_lock_at(minute_later).await,
        "a vault created long after launch is not locked again a minute later"
    );
    assert_eq!(betterm.vault_status(), VaultStatus::Unlocked);
}
