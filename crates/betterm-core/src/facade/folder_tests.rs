//! Header sync against a folder, through the facade (ADR 0011, D3, D4 and D10): the open vault stores its header, a
//! repeat is a no-op, a header that does not verify is refused, and a locked vault does not sync.

use betterm_secret::SecretString;
use betterm_sync::{FileBackend, HeaderId, SyncBackend, WriterId};

use super::Betterm;
use super::folder_timer::FolderSyncTimer;
use super::sync_retry::PROPOSED_RETRY;
use crate::RecoveryCode;
use crate::error::ErrorCode;
use crate::host::{HostAuth, HostInput};
use crate::ssh_import::tests::Scratch;
use crate::vault::test_kdf;

const PASSWORD: &str = "folder-sync-test-password";

/// A Betterm with a new vault in `scratch`, created and open.
fn unlocked(scratch: &Scratch) -> Betterm {
    let betterm = Betterm::with_test_vault(scratch.path().join("vault.betterm"), test_kdf());
    betterm
        .create_vault(SecretString::new(PASSWORD.to_owned()))
        .expect("the vault is created");
    betterm
}

fn folder(scratch: &Scratch) -> FileBackend {
    folder_as(scratch, 0x31)
}

/// The folder of `scratch` as the device whose writer identifier is `writer` (every byte of it is `writer`).
fn folder_as(scratch: &Scratch, writer: u8) -> FileBackend {
    FileBackend::new(
        scratch.path().join("folder"),
        WriterId::from_bytes([writer; 16]),
    )
}

#[tokio::test]
async fn the_open_vault_stores_its_header_and_selects_it() {
    let scratch = Scratch::new("folder-sync-first");
    let betterm = unlocked(&scratch);
    let backend = folder(&scratch);

    let sync = betterm.folder_header_sync(&backend).await.expect("sync");
    let stored = backend.list_headers().await.expect("list");
    assert_eq!(stored.len(), 1, "the header is stored once");
    assert_eq!(sync.selected, Some(stored[0]));
    assert!(sync.refused.is_empty());
}

#[tokio::test]
async fn a_repeat_sync_stores_nothing_new_and_selects_the_same_header() {
    let scratch = Scratch::new("folder-sync-repeat");
    let betterm = unlocked(&scratch);
    let backend = folder(&scratch);

    let first = betterm.folder_header_sync(&backend).await.expect("first");
    let second = betterm.folder_header_sync(&backend).await.expect("second");
    assert_eq!(first, second);
    assert_eq!(backend.list_headers().await.expect("list").len(), 1);
}

#[tokio::test]
async fn a_header_that_does_not_verify_is_refused_and_not_selected() {
    let scratch = Scratch::new("folder-sync-refuse");
    let betterm = unlocked(&scratch);
    let backend = folder(&scratch);
    let own = betterm
        .folder_header_sync(&backend)
        .await
        .expect("first")
        .selected;

    let junk = HeaderId([9; 16]);
    backend
        .put_header(junk, b"not a header", 0)
        .await
        .expect("the folder stores the bytes");
    let sync = betterm.folder_header_sync(&backend).await.expect("sync");
    assert_eq!(sync.refused, vec![junk]);
    assert_eq!(
        sync.selected, own,
        "the vault's own header is still selected"
    );
}

#[tokio::test]
async fn a_locked_vault_does_not_sync() {
    let scratch = Scratch::new("folder-sync-locked");
    let betterm = unlocked(&scratch);
    let backend = folder(&scratch);
    betterm.lock_vault();

    let error = betterm
        .folder_header_sync(&backend)
        .await
        .expect_err("a locked vault refuses to sync");
    assert_eq!(error.code(), ErrorCode::VaultLocked);
    assert!(backend.list_headers().await.expect("list").is_empty());
}

fn host(name: &str, port: u16) -> HostInput {
    HostInput {
        name: name.to_owned(),
        group: None,
        hostname: "127.0.0.1".to_owned(),
        port,
        username: "sync-user".to_owned(),
        tags: vec![],
        auth: Some(HostAuth::Password(SecretString::new(
            "sync-password".to_owned(),
        ))),
    }
}

#[tokio::test]
async fn two_devices_exchange_records_through_the_folder() {
    // The second device is a copy of the vault file under the same key, so it holds the first device's record and
    // gains only what it writes (ADR 0007, accept rule).
    let scratch_a = Scratch::new("record-sync-a");
    let a = unlocked(&scratch_a);
    a.add_host(host("first", 22)).expect("a adds a host");
    let backend = folder(&scratch_a);
    let first = a.folder_record_sync(&backend).await.expect("a syncs");
    assert_eq!((first.pushed, first.pulled), (1, 0));

    let scratch_b = Scratch::new("record-sync-b");
    std::fs::copy(
        scratch_a.path().join("vault.betterm"),
        scratch_b.path().join("vault.betterm"),
    )
    .expect("copy the vault");
    let b = Betterm::with_test_vault(scratch_b.path().join("vault.betterm"), test_kdf());
    b.unlock_vault(SecretString::new(PASSWORD.to_owned()))
        .expect("b unlocks the copy");
    let b_first = b.folder_record_sync(&backend).await.expect("b syncs");
    assert_eq!(
        (b_first.pushed, b_first.pulled),
        (0, 0),
        "b already holds the folder's record"
    );

    b.add_host(host("second", 2222)).expect("b adds a host");
    let b_second = b.folder_record_sync(&backend).await.expect("b pushes");
    assert_eq!(b_second.pushed, 1);

    let a_second = a.folder_record_sync(&backend).await.expect("a pulls");
    assert_eq!(a_second.pulled, 1);
    assert_eq!(a.list_hosts().len(), 2);
}

#[tokio::test]
async fn a_child_record_that_arrives_first_is_applied_in_the_same_sync() {
    // The folder holds an item and its edit. A device that started before the item existed takes both in one sync,
    // whichever the listing returns first.
    let scratch_a = Scratch::new("record-sync-order-a");
    let a = unlocked(&scratch_a);
    let scratch_c = Scratch::new("record-sync-order-c");
    std::fs::copy(
        scratch_a.path().join("vault.betterm"),
        scratch_c.path().join("vault.betterm"),
    )
    .expect("copy before the item");
    let c = Betterm::with_test_vault(scratch_c.path().join("vault.betterm"), test_kdf());
    c.unlock_vault(SecretString::new(PASSWORD.to_owned()))
        .expect("c unlocks");

    let created = a.add_host(host("item", 22)).expect("a adds the item");
    a.update_host(&created.id, host("item", 2222))
        .expect("a edits it");
    let backend = folder(&scratch_a);
    a.folder_record_sync(&backend).await.expect("a pushes");

    let sync = c.folder_record_sync(&backend).await.expect("c syncs");
    assert_eq!(sync.pulled, 2);
    assert!(sync.pending.is_empty());
    assert_eq!(c.list_hosts().len(), 1);
    assert_eq!(c.list_hosts()[0].port, 2222);
}

#[tokio::test]
async fn a_record_that_does_not_verify_is_refused_and_not_applied() {
    let scratch = Scratch::new("record-sync-refuse");
    let betterm = unlocked(&scratch);
    betterm.add_host(host("mine", 22)).expect("adds");
    let backend = folder(&scratch);
    let junk = betterm_sync::RecordId([0xee; 16]);
    backend
        .put_record(junk, b"not a record")
        .await
        .expect("the folder stores the bytes");

    let sync = betterm.folder_record_sync(&backend).await.expect("sync");
    assert_eq!(sync.refused, vec![junk]);
    assert_eq!(sync.pulled, 0);
    assert_eq!(betterm.list_hosts().len(), 1);
}

#[tokio::test]
async fn a_pass_writes_one_manifest_and_a_repeat_pass_writes_none() {
    let scratch = Scratch::new("manifest-pass");
    let a = unlocked(&scratch);
    a.add_host(host("first", 22)).expect("a adds a host");
    let backend = folder_as(&scratch, 0x31);

    let first = a.folder_sync_pass(&backend).await.expect("first pass");
    assert_eq!(first.records.pushed, 1);
    assert_eq!(first.manifest.written, Some(1));
    let second = a.folder_sync_pass(&backend).await.expect("second pass");
    assert_eq!(
        second.manifest.written, None,
        "the newest manifest already lists these heads"
    );
    assert_eq!(backend.get_manifests().await.expect("list").len(), 1);
}

#[tokio::test]
async fn a_second_device_pulls_the_records_and_finds_nothing_missing() {
    // The second device is a copy of the vault from before the second host. Its pass pulls that host's record, and the
    // newest manifest lists exactly the heads it then holds, so it writes no manifest of its own.
    let scratch_a = Scratch::new("manifest-two-a");
    let a = unlocked(&scratch_a);
    a.add_host(host("first", 22)).expect("a adds a host");
    let backend_a = folder_as(&scratch_a, 0x31);
    a.folder_sync_pass(&backend_a)
        .await
        .expect("a's first pass");

    let scratch_b = Scratch::new("manifest-two-b");
    std::fs::copy(
        scratch_a.path().join("vault.betterm"),
        scratch_b.path().join("vault.betterm"),
    )
    .expect("copy the vault");
    let b = Betterm::with_test_vault(scratch_b.path().join("vault.betterm"), test_kdf());
    b.unlock_vault(SecretString::new(PASSWORD.to_owned()))
        .expect("b unlocks the copy");

    a.add_host(host("second", 2222))
        .expect("a adds a second host");
    let a_second = a
        .folder_sync_pass(&backend_a)
        .await
        .expect("a's second pass");
    assert_eq!(a_second.manifest.written, Some(2));

    let backend_b = folder_as(&scratch_a, 0x32);
    let b_pass = b.folder_sync_pass(&backend_b).await.expect("b's pass");
    assert_eq!(b_pass.records.pulled, 1);
    assert_eq!(b_pass.manifest.missing, 0);
    assert_eq!(b_pass.manifest.written, None);
    assert_eq!(b.list_hosts().len(), 2);
}

#[tokio::test]
async fn a_head_a_manifest_lists_and_the_folder_lacks_is_missing_on_another_device() {
    // The manifest reaches the folder, but the record it lists does not: a folder that withholds a record.
    let scratch_a = Scratch::new("manifest-missing-a");
    let a = unlocked(&scratch_a);
    a.add_host(host("first", 22)).expect("a adds a host");
    let backend_a = folder_as(&scratch_a, 0x31);
    a.folder_sync_pass(&backend_a)
        .await
        .expect("a's first pass");

    let scratch_b = Scratch::new("manifest-missing-b");
    std::fs::copy(
        scratch_a.path().join("vault.betterm"),
        scratch_b.path().join("vault.betterm"),
    )
    .expect("copy the vault");
    let b = Betterm::with_test_vault(scratch_b.path().join("vault.betterm"), test_kdf());
    b.unlock_vault(SecretString::new(PASSWORD.to_owned()))
        .expect("b unlocks the copy");

    a.add_host(host("second", 2222))
        .expect("a adds a second host");
    a.folder_manifest_sync(&backend_a)
        .await
        .expect("the manifest only");

    let backend_b = folder_as(&scratch_a, 0x32);
    let sync = b.folder_manifest_sync(&backend_b).await.expect("b checks");
    assert_eq!(sync.missing, 1);
    assert_eq!(sync.pending, 0);
}

#[tokio::test]
async fn two_devices_with_a_withheld_record_do_not_write_manifests_in_turns() {
    // The folder withholds one record. The newest manifest lists every head both devices hold, so neither writes again
    // (ADR 0011, D11). A rule that wrote whenever the heads differed would write forever here.
    let scratch_a = Scratch::new("manifest-turns-a");
    let a = unlocked(&scratch_a);
    a.add_host(host("first", 22)).expect("a adds a host");
    let backend_a = folder_as(&scratch_a, 0x31);
    a.folder_sync_pass(&backend_a)
        .await
        .expect("a's first pass");

    let scratch_b = Scratch::new("manifest-turns-b");
    std::fs::copy(
        scratch_a.path().join("vault.betterm"),
        scratch_b.path().join("vault.betterm"),
    )
    .expect("copy the vault");
    let b = Betterm::with_test_vault(scratch_b.path().join("vault.betterm"), test_kdf());
    b.unlock_vault(SecretString::new(PASSWORD.to_owned()))
        .expect("b unlocks the copy");

    a.add_host(host("second", 2222))
        .expect("a adds a second host");
    a.folder_manifest_sync(&backend_a)
        .await
        .expect("the manifest reaches the folder, the record does not");

    let backend_b = folder_as(&scratch_a, 0x32);
    let b_sync = b.folder_manifest_sync(&backend_b).await.expect("b checks");
    assert_eq!(b_sync.written, None, "the newest manifest lists b's heads");
    assert_eq!(b_sync.missing, 1);
    let a_sync = a.folder_manifest_sync(&backend_a).await.expect("a checks");
    assert_eq!(a_sync.written, None);
    assert_eq!(backend_a.get_manifests().await.expect("list").len(), 2);
}

/// The idle interval of the timer tests. It is an implementer decision (ADR 0011, D12).
const IDLE: std::time::Duration = std::time::Duration::from_secs(300);

/// A folder that cannot be reached: a file stands where the folder should be, so every pass is unreachable.
fn blocked_folder(scratch: &Scratch) -> (FileBackend, std::path::PathBuf) {
    let root = scratch.path().join("folder");
    std::fs::write(&root, b"not a folder").expect("a file in place of the folder");
    (
        FileBackend::new(root.clone(), WriterId::from_bytes([0x31; 16])),
        root,
    )
}

#[tokio::test(start_paused = true)]
async fn an_unreachable_folder_is_retried_after_a_jittered_wait() {
    let scratch = Scratch::new("timer-retry");
    let betterm = unlocked(&scratch);
    let (backend, _root) = blocked_folder(&scratch);
    let mut timer = FolderSyncTimer::new(PROPOSED_RETRY, IDLE, 7);

    let started = tokio::time::Instant::now();
    let outcome = timer.cycle(&betterm, &backend).await;
    let waited = started.elapsed();
    assert_eq!(
        outcome.err().map(|e| e.code()),
        Some(ErrorCode::Unreachable)
    );
    assert!(
        waited >= std::time::Duration::from_secs(15)
            && waited <= std::time::Duration::from_secs(30),
        "the first retry waits between 15 and 30 seconds, not {waited:?}"
    );
}

#[tokio::test(start_paused = true)]
async fn after_the_retry_bound_the_timer_idles_and_then_starts_the_retries_again() {
    let scratch = Scratch::new("timer-bound");
    let betterm = unlocked(&scratch);
    let (backend, _root) = blocked_folder(&scratch);
    let mut timer = FolderSyncTimer::new(PROPOSED_RETRY, IDLE, 7);

    for _ in 0..PROPOSED_RETRY.max_retries {
        let _ = timer.cycle(&betterm, &backend).await;
    }
    let started = tokio::time::Instant::now();
    let _ = timer.cycle(&betterm, &backend).await;
    assert_eq!(
        started.elapsed(),
        IDLE,
        "the bound is used up: wait the idle interval"
    );

    let started = tokio::time::Instant::now();
    let _ = timer.cycle(&betterm, &backend).await;
    let waited = started.elapsed();
    assert!(
        waited >= std::time::Duration::from_secs(15)
            && waited <= std::time::Duration::from_secs(30),
        "after the idle interval the count starts again, and the wait is {waited:?}"
    );
}

#[tokio::test(start_paused = true)]
async fn a_trigger_ends_a_retry_wait_and_a_recovered_folder_waits_the_idle_interval() {
    let scratch = Scratch::new("timer-trigger");
    let betterm = unlocked(&scratch);
    let (backend, root) = blocked_folder(&scratch);
    let mut timer = FolderSyncTimer::new(PROPOSED_RETRY, IDLE, 7);
    let _ = timer.cycle(&betterm, &backend).await;

    timer.trigger();
    let started = tokio::time::Instant::now();
    let _ = timer.cycle(&betterm, &backend).await;
    assert!(
        started.elapsed() < std::time::Duration::from_secs(1),
        "a stored trigger ends the retry wait at once"
    );

    std::fs::remove_file(&root).expect("the folder becomes reachable");
    let started = tokio::time::Instant::now();
    let outcome = timer.cycle(&betterm, &backend).await;
    assert!(outcome.is_ok(), "the reachable folder syncs");
    assert_eq!(started.elapsed(), IDLE, "after success the timer idles");
}

/// A vault in `scratch` with its recovery code, created and open.
fn unlocked_with_code(scratch: &Scratch) -> (Betterm, RecoveryCode) {
    let betterm = Betterm::with_test_vault(scratch.path().join("vault.betterm"), test_kdf());
    let code = betterm
        .create_vault(SecretString::new(PASSWORD.to_owned()))
        .expect("the vault is created");
    (betterm, code)
}

const JOINED_PASSWORD: &str = "the joined device password";

#[tokio::test]
async fn a_clean_device_joins_with_the_recovery_code_and_pulls_every_record() {
    let scratch_a = Scratch::new("join-a");
    let (a, code) = unlocked_with_code(&scratch_a);
    a.add_host(host("first", 22)).expect("a adds a host");
    a.add_host(host("second", 2222))
        .expect("a adds a second host");
    a.folder_sync_pass(&folder_as(&scratch_a, 0x31))
        .await
        .expect("a publishes");

    let scratch_b = Scratch::new("join-b");
    let b = Betterm::with_test_vault(scratch_b.path().join("vault.betterm"), test_kdf());
    let pass = b
        .join_folder_vault(
            &folder_as(&scratch_a, 0x32),
            SecretString::new(code.expose_secret().to_owned()),
            SecretString::new(JOINED_PASSWORD.to_owned()),
            WriterId::from_bytes([0x32; 16]),
        )
        .await
        .expect("b joins");
    assert_eq!(pass.records.pulled, 2);
    assert_eq!(b.list_hosts().len(), 2);

    let reopened = Betterm::with_test_vault(scratch_b.path().join("vault.betterm"), test_kdf());
    reopened
        .unlock_vault(SecretString::new(JOINED_PASSWORD.to_owned()))
        .expect("the new password opens the joined file");
    assert_eq!(reopened.list_hosts().len(), 2);
}

#[tokio::test]
async fn a_recovery_code_of_another_vault_joins_nothing_and_writes_no_file() {
    let scratch_a = Scratch::new("join-wrong-a");
    let (a, _code) = unlocked_with_code(&scratch_a);
    a.folder_sync_pass(&folder_as(&scratch_a, 0x31))
        .await
        .expect("a publishes");

    let scratch_c = Scratch::new("join-wrong-c");
    let (_c, other_code) = unlocked_with_code(&scratch_c);

    let scratch_b = Scratch::new("join-wrong-b");
    let path_b = scratch_b.path().join("vault.betterm");
    let b = Betterm::with_test_vault(path_b.clone(), test_kdf());
    let error = b
        .join_folder_vault(
            &folder_as(&scratch_a, 0x32),
            SecretString::new(other_code.expose_secret().to_owned()),
            SecretString::new(JOINED_PASSWORD.to_owned()),
            WriterId::from_bytes([0x32; 16]),
        )
        .await
        .err()
        .map(|e| e.code());
    assert_eq!(error, Some(ErrorCode::RecoveryInvalid));
    assert!(!path_b.exists(), "a refused join leaves no file");
}

#[tokio::test]
async fn a_junk_header_in_the_folder_is_refused_and_the_join_still_works() {
    let scratch_a = Scratch::new("join-junk-a");
    let (a, code) = unlocked_with_code(&scratch_a);
    a.add_host(host("first", 22)).expect("a adds a host");
    let backend_a = folder_as(&scratch_a, 0x31);
    a.folder_sync_pass(&backend_a).await.expect("a publishes");
    backend_a
        .put_header(HeaderId([9; 16]), b"not a header", 0)
        .await
        .expect("the folder stores the junk bytes");

    let scratch_b = Scratch::new("join-junk-b");
    let b = Betterm::with_test_vault(scratch_b.path().join("vault.betterm"), test_kdf());
    b.join_folder_vault(
        &folder_as(&scratch_a, 0x32),
        SecretString::new(code.expose_secret().to_owned()),
        SecretString::new(JOINED_PASSWORD.to_owned()),
        WriterId::from_bytes([0x32; 16]),
    )
    .await
    .expect("b joins past the junk");
    assert_eq!(b.list_hosts().len(), 1);
}
