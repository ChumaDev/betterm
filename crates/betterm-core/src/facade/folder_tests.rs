//! Header sync against a folder, through the facade (ADR 0011, D3, D4 and D10): the open vault stores its header, a
//! repeat is a no-op, a header that does not verify is refused, and a locked vault does not sync.

use betterm_secret::SecretString;
use std::time::{Duration, Instant};

use betterm_sync::{
    Capabilities, Cursor, FileBackend, HeaderId, PutOutcome, RecordId, RecordPage, SyncBackend,
    SyncError, WriterId,
};

use super::Betterm;
use super::folder_timer::FolderSyncTimer;
use super::sync_retry::RetryPolicy;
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
    std::fs::create_dir_all(scratch.path().join("folder")).expect("the folder");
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
    assert_eq!(a.list_hosts().expect("the vault is open").len(), 2);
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
    assert_eq!(c.list_hosts().expect("the vault is open").len(), 1);
    assert_eq!(c.list_hosts().expect("the vault is open")[0].port, 2222);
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
    assert_eq!(betterm.list_hosts().expect("the vault is open").len(), 1);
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
    assert_eq!(b.list_hosts().expect("the vault is open").len(), 2);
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

/// Short timer settings for the tests, on the real clock. The folder runs on the blocking pool, and a paused clock
/// would advance past a deadline before a blocking call returns.
const FAST: RetryPolicy = RetryPolicy {
    first: Duration::from_millis(200),
    cap: Duration::from_millis(800),
    max_retries: 3,
};
const IDLE: Duration = Duration::from_millis(400);

/// A folder that cannot be reached: a file stands where the folder should be, so every pass fails.
fn blocked_folder(scratch: &Scratch) -> (FileBackend, std::path::PathBuf) {
    let root = scratch.path().join("folder");
    std::fs::write(&root, b"not a folder").expect("a file in place of the folder");
    (
        FileBackend::new(root.clone(), WriterId::from_bytes([0x31; 16])),
        root,
    )
}

/// A backend whose every call never returns, as a folder on a stalled share looks to the timer.
struct Stalled;

impl SyncBackend for Stalled {
    fn capabilities(&self) -> Capabilities {
        Capabilities {
            conditional_writes: false,
        }
    }
    async fn list_records(&self, _cursor: Option<Cursor>) -> Result<RecordPage, SyncError> {
        std::future::pending().await
    }
    async fn get_record(&self, _record_id: RecordId) -> Result<Option<Vec<u8>>, SyncError> {
        std::future::pending().await
    }
    async fn put_record(
        &self,
        _record_id: RecordId,
        _bytes: &[u8],
    ) -> Result<PutOutcome, SyncError> {
        std::future::pending().await
    }
    async fn list_headers(&self) -> Result<Vec<HeaderId>, SyncError> {
        std::future::pending().await
    }
    async fn get_header(&self, _header_id: HeaderId) -> Result<Option<Vec<u8>>, SyncError> {
        std::future::pending().await
    }
    async fn put_header(
        &self,
        _header_id: HeaderId,
        _bytes: &[u8],
        _expected_header_revision: u64,
    ) -> Result<PutOutcome, SyncError> {
        std::future::pending().await
    }
    async fn get_manifests(&self) -> Result<Vec<Vec<u8>>, SyncError> {
        std::future::pending().await
    }
    async fn put_manifest(
        &self,
        _sequence: u64,
        _bytes: &[u8],
        _expected_sequence: u64,
    ) -> Result<PutOutcome, SyncError> {
        std::future::pending().await
    }
}

#[tokio::test]
async fn an_unreachable_folder_is_retried_after_a_jittered_wait() {
    let scratch = Scratch::new("timer-retry");
    let betterm = unlocked(&scratch);
    let (backend, _root) = blocked_folder(&scratch);
    let mut timer = FolderSyncTimer::new(FAST, IDLE, 7);

    let started = Instant::now();
    let outcome = timer.cycle(&betterm, &backend).await;
    let waited = started.elapsed();
    assert_eq!(
        outcome.err().map(|e| e.code()),
        Some(ErrorCode::Unreachable)
    );
    assert!(
        waited >= Duration::from_millis(100) && waited < Duration::from_millis(600),
        "the first retry waits 100 to 200 ms, not {waited:?}"
    );
}

#[tokio::test]
async fn after_the_retry_bound_the_timer_idles_and_then_starts_the_retries_again() {
    let scratch = Scratch::new("timer-bound");
    let betterm = unlocked(&scratch);
    let (backend, _root) = blocked_folder(&scratch);
    let mut timer = FolderSyncTimer::new(FAST, IDLE, 7);

    for _ in 0..FAST.max_retries {
        let _ = timer.cycle(&betterm, &backend).await;
    }
    let started = Instant::now();
    let _ = timer.cycle(&betterm, &backend).await;
    let waited = started.elapsed();
    assert!(
        waited >= IDLE && waited < IDLE + Duration::from_millis(300),
        "the bound is used up, so the timer waits the idle interval: {waited:?}"
    );

    let started = Instant::now();
    let _ = timer.cycle(&betterm, &backend).await;
    assert!(
        started.elapsed() < Duration::from_millis(350),
        "after the idle interval the count starts again, and the first retry is short"
    );
}

#[tokio::test]
async fn a_trigger_from_another_task_ends_a_retry_wait() {
    // The wait would be five seconds. The trigger comes from another task while `cycle` holds the timer, which is the
    // case a `&mut self` signature cannot serve without a shared handle.
    let long = RetryPolicy {
        first: Duration::from_secs(5),
        cap: Duration::from_secs(5),
        max_retries: 3,
    };
    let scratch = Scratch::new("timer-trigger-live");
    let betterm = unlocked(&scratch);
    let (backend, _root) = blocked_folder(&scratch);
    let mut timer = FolderSyncTimer::new(long, IDLE, 7);
    let trigger = timer.trigger_handle();

    let started = Instant::now();
    let (outcome, ()) = tokio::join!(timer.cycle(&betterm, &backend), async {
        tokio::time::sleep(Duration::from_millis(50)).await;
        trigger.trigger();
    });
    assert!(outcome.is_err());
    assert!(
        started.elapsed() < Duration::from_secs(2),
        "the trigger ends the five second wait, not {:?}",
        started.elapsed()
    );
}

#[tokio::test]
async fn a_stored_trigger_ends_the_next_wait_and_a_recovered_folder_idles() {
    let long = RetryPolicy {
        first: Duration::from_secs(2),
        cap: Duration::from_secs(2),
        max_retries: 3,
    };
    let scratch = Scratch::new("timer-trigger-stored");
    let betterm = unlocked(&scratch);
    let (backend, root) = blocked_folder(&scratch);
    let mut timer = FolderSyncTimer::new(long, IDLE, 7);
    let _ = timer.cycle(&betterm, &backend).await;

    timer.trigger_handle().trigger();
    let started = Instant::now();
    let _ = timer.cycle(&betterm, &backend).await;
    assert!(
        started.elapsed() < Duration::from_secs(1),
        "a stored trigger ends the two second wait at once"
    );

    std::fs::remove_file(&root).expect("the file goes");
    std::fs::create_dir(&root).expect("the folder becomes reachable");
    let started = Instant::now();
    let outcome = timer.cycle(&betterm, &backend).await;
    assert!(outcome.is_ok(), "the reachable folder syncs");
    // The lower bound is what tells an idle wait from a retry. The upper bound would only measure scheduler noise, because the
    // test runs next to the others in one process.
    let waited = started.elapsed();
    assert!(waited >= IDLE, "after success the timer idles: {waited:?}");
}

#[tokio::test]
async fn a_pass_that_never_returns_is_unreachable_at_the_deadline() {
    let scratch = Scratch::new("timer-deadline");
    let betterm = unlocked(&scratch);
    let mut timer =
        FolderSyncTimer::new(FAST, IDLE, 7).with_pass_deadline(Duration::from_millis(150));

    let started = Instant::now();
    let outcome = timer.cycle(&betterm, &Stalled).await;
    let waited = started.elapsed();
    assert_eq!(
        outcome.err().map(|e| e.code()),
        Some(ErrorCode::Unreachable)
    );
    assert!(
        waited >= Duration::from_millis(150) && waited < Duration::from_secs(2),
        "the pass is cut at the deadline, not {waited:?}"
    );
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
    b.join_folder_vault(
        &folder_as(&scratch_a, 0x32),
        SecretString::new(code.expose_secret().to_owned()),
        SecretString::new(JOINED_PASSWORD.to_owned()),
    )
    .await
    .expect("b joins");
    let pass = b
        .folder_sync_pass(&folder_as(&scratch_a, 0x32))
        .await
        .expect("b pulls the records");
    assert_eq!(pass.records.pulled, 2);
    assert_eq!(b.list_hosts().expect("the vault is open").len(), 2);

    drop(b);
    let reopened = Betterm::with_test_vault(scratch_b.path().join("vault.betterm"), test_kdf());
    reopened
        .unlock_vault(SecretString::new(JOINED_PASSWORD.to_owned()))
        .expect("the new password opens the joined file");
    assert_eq!(reopened.list_hosts().expect("the vault is open").len(), 2);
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
    )
    .await
    .expect("b joins past the junk");
    b.folder_sync_pass(&folder_as(&scratch_a, 0x32))
        .await
        .expect("b pulls the records");
    assert_eq!(b.list_hosts().expect("the vault is open").len(), 1);
}

#[tokio::test]
async fn a_copy_of_a_header_under_another_name_is_refused_and_the_pass_goes_on() {
    // ADR 0011, D10: a file is accepted under its own name. A copy of a valid header under another name used to fail the
    // header pass on every device, because selection saw one id twice.
    let scratch = Scratch::new("copy-header");
    let a = unlocked(&scratch);
    a.add_host(host("first", 22)).expect("a adds a host");
    let backend = folder_as(&scratch, 0x31);
    a.folder_sync_pass(&backend).await.expect("a publishes");
    let original = backend.list_headers().await.expect("list")[0];
    let bytes = backend
        .get_header(original)
        .await
        .expect("read")
        .expect("present");
    let copy = HeaderId([0xEE; 16]);
    backend
        .put_header(copy, &bytes, 0)
        .await
        .expect("the copy is stored");

    let pass = a
        .folder_sync_pass(&backend)
        .await
        .expect("the pass goes on");
    assert_eq!(pass.header.refused, vec![copy]);
    assert_eq!(pass.header.selected, Some(original));
}

#[tokio::test]
async fn a_record_the_folder_lists_is_not_sent_again_and_the_file_under_its_name_is_not_replaced() {
    // ADR 0011, D15: a record the folder lists is not sent again, so a file another writer put under its name stays as it is.
    // The new record still moves.
    let scratch = Scratch::new("listed-record");
    let a = unlocked(&scratch);
    a.add_host(host("first", 22)).expect("a adds a host");
    a.add_host(host("second", 2222))
        .expect("a adds a second host");
    let backend = folder_as(&scratch, 0x31);
    a.folder_sync_pass(&backend).await.expect("a publishes");

    let records = scratch.path().join("folder").join("records");
    let victim = std::fs::read_dir(&records)
        .expect("the records folder")
        .next()
        .expect("a record file")
        .expect("the entry")
        .path();
    std::fs::write(&victim, b"overwritten by another writer").expect("overwrite");

    a.add_host(host("third", 2223))
        .expect("a adds a third host");
    let pass = a
        .folder_sync_pass(&backend)
        .await
        .expect("the pass goes on");
    assert!(
        pass.records.refused.is_empty(),
        "nothing listed is sent again"
    );
    assert_eq!(pass.records.pushed, 1, "the new record still moves");
    assert_eq!(
        std::fs::read(&victim).expect("read"),
        b"overwritten by another writer",
        "the file under the name is not replaced"
    );
}

#[tokio::test]
async fn a_damaged_manifest_and_one_with_a_huge_sequence_do_not_stop_the_manifest_pass() {
    let scratch = Scratch::new("damaged-manifests");
    let a = unlocked(&scratch);
    a.add_host(host("first", 22)).expect("a adds a host");
    let backend = folder_as(&scratch, 0x31);
    backend
        .put_manifest(u64::MAX, b"not a manifest", 0)
        .await
        .expect("a file that is not a manifest");
    backend
        .put_manifest(2, b"short", 0)
        .await
        .expect("a second damaged file");

    let pass = a
        .folder_sync_pass(&backend)
        .await
        .expect("the pass goes on");
    assert_eq!(pass.manifest.refused, 2);
    assert_eq!(
        pass.manifest.written,
        Some(1),
        "the next sequence follows verified manifests, and there are none"
    );
}

#[tokio::test]
async fn two_devices_that_each_miss_the_others_head_write_once_each_and_then_stop() {
    // ADR 0011, D11: each device's heads are missing from the other's view. A rule that compares with one manifest wrote
    // without end here. The union of listed heads grows, so each device stops once its heads are in it.
    let scratch_a = Scratch::new("mutual-a");
    let a = unlocked(&scratch_a);
    a.add_host(host("first", 22)).expect("a adds a host");
    let backend_a = folder_as(&scratch_a, 0x31);
    a.folder_sync_pass(&backend_a)
        .await
        .expect("a's first pass");

    let scratch_b = Scratch::new("mutual-b");
    std::fs::copy(
        scratch_a.path().join("vault.betterm"),
        scratch_b.path().join("vault.betterm"),
    )
    .expect("copy the vault");
    let b = Betterm::with_test_vault(scratch_b.path().join("vault.betterm"), test_kdf());
    b.unlock_vault(SecretString::new(PASSWORD.to_owned()))
        .expect("b unlocks the copy");
    let backend_b = folder_as(&scratch_a, 0x32);

    a.add_host(host("second", 2222))
        .expect("a adds a second host");
    assert_eq!(
        a.folder_manifest_sync(&backend_a).await.expect("a").written,
        Some(2)
    );
    b.add_host(host("third", 2223)).expect("b adds a host");
    assert_eq!(
        b.folder_manifest_sync(&backend_b).await.expect("b").written,
        Some(3)
    );

    assert_eq!(
        a.folder_manifest_sync(&backend_a)
            .await
            .expect("a again")
            .written,
        None
    );
    assert_eq!(
        b.folder_manifest_sync(&backend_b)
            .await
            .expect("b again")
            .written,
        None
    );
    assert_eq!(backend_a.get_manifests().await.expect("list").len(), 3);
}

#[tokio::test]
async fn a_join_ignores_a_copy_of_a_header_under_another_name() {
    let scratch_a = Scratch::new("join-copy-a");
    let (a, code) = unlocked_with_code(&scratch_a);
    a.add_host(host("first", 22)).expect("a adds a host");
    let backend_a = folder_as(&scratch_a, 0x31);
    a.folder_sync_pass(&backend_a).await.expect("a publishes");
    let original = backend_a.list_headers().await.expect("list")[0];
    let bytes = backend_a
        .get_header(original)
        .await
        .expect("read")
        .expect("present");
    backend_a
        .put_header(HeaderId([0xDD; 16]), &bytes, 0)
        .await
        .expect("the copy is stored");

    let scratch_b = Scratch::new("join-copy-b");
    let b = Betterm::with_test_vault(scratch_b.path().join("vault.betterm"), test_kdf());
    b.join_folder_vault(
        &folder_as(&scratch_a, 0x32),
        SecretString::new(code.expose_secret().to_owned()),
        SecretString::new(JOINED_PASSWORD.to_owned()),
    )
    .await
    .expect("the join ignores the copy and goes on");
    b.folder_sync_pass(&folder_as(&scratch_a, 0x32))
        .await
        .expect("b pulls the records");
    assert_eq!(b.list_hosts().expect("the vault is open").len(), 1);
}

#[tokio::test]
async fn a_manifest_name_taken_by_another_file_is_skipped_for_the_next_sequence() {
    // A call a deadline cut may still be running, or a damaged file may hold the name. Nothing is overwritten: the write takes
    // the next sequence.
    let scratch = Scratch::new("manifest-taken");
    let a = unlocked(&scratch);
    a.add_host(host("first", 22)).expect("a adds a host");
    let backend = folder_as(&scratch, 0x31);
    backend
        .put_manifest(1, b"a file that holds the name", 0)
        .await
        .expect("the name is taken");

    let pass = a
        .folder_sync_pass(&backend)
        .await
        .expect("the pass goes on");
    assert_eq!(pass.manifest.written, Some(2));
    assert_eq!(
        backend.get_manifests().await.expect("list").len(),
        2,
        "the file that took the name is still there"
    );
}

#[test]
fn the_device_writer_is_created_once_beside_the_vault_and_differs_between_devices() {
    // ADR 0011, D2 and D3: one writer per device. It is local state, kept beside the vault file, and it is not in the vault.
    let scratch_a = Scratch::new("device-writer-a");
    let a = unlocked(&scratch_a);
    let first = a.device_writer().expect("created");
    assert_eq!(a.device_writer().expect("kept"), first);
    assert!(scratch_a.path().join("vault.betterm.writer").exists());

    let scratch_b = Scratch::new("device-writer-b");
    let b = unlocked(&scratch_b);
    assert_ne!(b.device_writer().expect("created"), first);
}

#[test]
fn a_writer_file_with_uppercase_hex_is_refused() {
    // ADR 0011, D13: the writer file holds lowercase hex, as the device writes it. The same bytes in capitals are another text.
    let scratch = Scratch::new("device-writer-uppercase");
    let a = unlocked(&scratch);
    a.device_writer().expect("created");
    std::fs::write(
        scratch.path().join("vault.betterm.writer"),
        format!("{}\n", "AB".repeat(16)),
    )
    .expect("the writer file is replaced");
    let error = a.device_writer().expect_err("uppercase is refused");
    assert_eq!(error.code(), ErrorCode::VaultIntegrity);
}

#[tokio::test]
async fn a_device_restores_in_the_folder_and_its_pass_publishes_a_verified_successor() {
    let scratch_a = Scratch::new("restore-folder-a");
    let (a, code) = unlocked_with_code(&scratch_a);
    a.add_host(host("first", 22)).expect("a adds a host");
    let backend = folder_as(&scratch_a, 0x31);
    a.folder_sync_pass(&backend).await.expect("a publishes");

    let scratch_b = Scratch::new("restore-folder-b");
    std::fs::copy(
        scratch_a.path().join("vault.betterm"),
        scratch_b.path().join("vault.betterm"),
    )
    .expect("copy the vault");
    let b = Betterm::with_test_vault(scratch_b.path().join("vault.betterm"), test_kdf());
    b.restore_vault_in_folder(
        &folder_as(&scratch_a, 0x32),
        SecretString::new(code.expose_secret().to_owned()),
        SecretString::new(JOINED_PASSWORD.to_owned()),
    )
    .await
    .expect("b restores in the folder");
    let pass = b
        .folder_sync_pass(&folder_as(&scratch_a, 0x32))
        .await
        .expect("b publishes the successor");
    assert!(pass.header.refused.is_empty(), "the successor verifies");

    drop(b);
    let reopened = Betterm::with_test_vault(scratch_b.path().join("vault.betterm"), test_kdf());
    reopened
        .unlock_vault(SecretString::new(JOINED_PASSWORD.to_owned()))
        .expect("the new password opens the restored file");
    assert_eq!(reopened.list_hosts().expect("the vault is open").len(), 1);
}

#[tokio::test]
async fn a_head_that_stays_missing_for_a_day_is_reported_and_forgotten_once_it_arrives() {
    // ADR 0007, item 21: a head that a manifest lists and this device lacks is reported after 24 hours, counted from the
    // first pass that found it missing. The count is kept beside the vault file, and it stops when the head arrives.
    let scratch_a = Scratch::new("missing-day-a");
    let a = unlocked(&scratch_a);
    a.add_host(host("first", 22)).expect("a adds a host");
    let backend_a = folder_as(&scratch_a, 0x31);
    a.folder_sync_pass(&backend_a)
        .await
        .expect("a's first pass");

    let scratch_b = Scratch::new("missing-day-b");
    std::fs::copy(
        scratch_a.path().join("vault.betterm"),
        scratch_b.path().join("vault.betterm"),
    )
    .expect("copy the vault");
    let b = Betterm::with_test_vault(scratch_b.path().join("vault.betterm"), test_kdf());
    b.unlock_vault(SecretString::new(PASSWORD.to_owned()))
        .expect("b unlocks the copy");
    let backend_b = folder_as(&scratch_a, 0x32);

    a.add_host(host("second", 2222))
        .expect("a adds a second host");
    a.folder_manifest_sync(&backend_a)
        .await
        .expect("the manifest reaches the folder, the record does not");

    const DAY: u64 = 86_400;
    let t0: u64 = 1_000_000;
    let first = b
        .folder_manifest_sync_at(&backend_b, t0)
        .await
        .expect("b checks");
    assert_eq!((first.missing, first.expired.len()), (1, 0));
    assert!(
        scratch_b.path().join("vault.betterm.missing").exists(),
        "the first-missing time is kept beside the vault"
    );

    let almost = b
        .folder_manifest_sync_at(&backend_b, t0 + DAY - 1)
        .await
        .expect("b checks again");
    assert!(almost.expired.is_empty(), "not yet a day");

    let day = b
        .folder_manifest_sync_at(&backend_b, t0 + DAY)
        .await
        .expect("b checks after a day");
    assert_eq!(day.expired.len(), 1, "a day has passed");

    a.folder_record_sync(&backend_a)
        .await
        .expect("a pushes its record");
    b.folder_record_sync(&backend_b).await.expect("b pulls it");
    let arrived = b
        .folder_manifest_sync_at(&backend_b, t0 + 2 * DAY)
        .await
        .expect("b checks once the head is here");
    assert_eq!((arrived.missing, arrived.expired.len()), (0, 0));
    assert_eq!(
        std::fs::read_to_string(scratch_b.path().join("vault.betterm.missing")).expect("read"),
        "",
        "the count is forgotten"
    );
}

#[tokio::test]
async fn a_head_still_missing_is_retried_sooner_than_the_idle_interval() {
    // ADR 0007, item 21: a pass that leaves a head missing repeats on the retry schedule, not on the idle interval. When the
    // head arrives, the timer idles again.
    let scratch_a = Scratch::new("missing-retry-a");
    let a = unlocked(&scratch_a);
    a.add_host(host("first", 22)).expect("a adds a host");
    let backend_a = folder_as(&scratch_a, 0x31);
    a.folder_sync_pass(&backend_a)
        .await
        .expect("a's first pass");

    let scratch_b = Scratch::new("missing-retry-b");
    std::fs::copy(
        scratch_a.path().join("vault.betterm"),
        scratch_b.path().join("vault.betterm"),
    )
    .expect("copy the vault");
    let b = Betterm::with_test_vault(scratch_b.path().join("vault.betterm"), test_kdf());
    b.unlock_vault(SecretString::new(PASSWORD.to_owned()))
        .expect("b unlocks the copy");
    let backend_b = folder_as(&scratch_a, 0x32);

    a.add_host(host("second", 2222))
        .expect("a adds a second host");
    a.folder_manifest_sync(&backend_a)
        .await
        .expect("the manifest reaches the folder, the record does not");

    // The idle interval is long here, so the pass itself, which reads a real folder, cannot make the wait look like the idle one
    // on a slow machine. The retry for a missing head is the short one, far below it.
    let long_idle = Duration::from_secs(5);
    let mut timer = FolderSyncTimer::new(FAST, long_idle, 7);
    let started = Instant::now();
    let pass = timer.cycle(&b, &backend_b).await.expect("the pass runs");
    assert_eq!(pass.manifest.missing, 1);
    let waited = started.elapsed();
    assert!(
        waited >= Duration::from_millis(100) && waited < long_idle,
        "the retry for a missing head is sooner than the idle interval, not {waited:?}"
    );

    a.folder_record_sync(&backend_a)
        .await
        .expect("a pushes its record");
    let started = Instant::now();
    let pass = timer.cycle(&b, &backend_b).await.expect("the head arrives");
    assert_eq!(pass.manifest.missing, 0);
    assert!(
        started.elapsed() >= IDLE,
        "with nothing missing the timer idles again"
    );
}

#[tokio::test]
async fn a_configured_sync_folder_serves_the_sync_join_and_restore_without_naming_it_again() {
    // The folder path is local state, kept beside the vault file, and the backend is built with the device's writer.
    let scratch_a = Scratch::new("configured-a");
    let (a, code) = unlocked_with_code(&scratch_a);
    let folder = scratch_a.path().join("folder");
    std::fs::create_dir_all(&folder).expect("the folder");
    assert_eq!(a.sync_folder().expect("read"), None);
    a.set_sync_folder(&folder).expect("set");
    assert_eq!(a.sync_folder().expect("read"), Some(folder.clone()));

    a.add_host(host("first", 22)).expect("a adds a host");
    let pass = a.sync_now().await.expect("a syncs");
    assert_eq!(pass.records.pushed, 1);

    let scratch_b = Scratch::new("configured-b");
    let b = Betterm::with_test_vault(scratch_b.path().join("vault.betterm"), test_kdf());
    b.set_sync_folder(&folder).expect("b sets the same folder");
    b.join_from_sync_folder(
        SecretString::new(code.expose_secret().to_owned()),
        SecretString::new(JOINED_PASSWORD.to_owned()),
    )
    .await
    .expect("b joins");
    let pulled = b.sync_now().await.expect("b pulls");
    assert_eq!(pulled.records.pulled, 1);
    assert_eq!(b.list_hosts().expect("the vault is open").len(), 1);

    let scratch_c = Scratch::new("configured-c");
    let c = Betterm::with_test_vault(scratch_c.path().join("vault.betterm"), test_kdf());
    let error = c.sync_now().await.err().map(|e| e.code());
    assert_eq!(
        error,
        Some(ErrorCode::Unreachable),
        "no folder set: nothing can be reached"
    );
}

#[tokio::test]
async fn a_restore_in_the_folder_publishes_the_local_header_it_names() {
    // ADR 0011, D3: a device whose header the folder does not hold publishes it first. The successor then names a header that
    // every other device can fetch, and no device waits for a parent that is not there.
    let scratch_a = Scratch::new("publish-first-a");
    let (a, code) = unlocked_with_code(&scratch_a);
    let backend_a = folder_as(&scratch_a, 0x31);
    assert!(backend_a.list_headers().await.expect("list").is_empty());

    let scratch_b = Scratch::new("publish-first-b");
    std::fs::copy(
        scratch_a.path().join("vault.betterm"),
        scratch_b.path().join("vault.betterm"),
    )
    .expect("copy the vault");
    let b = Betterm::with_test_vault(scratch_b.path().join("vault.betterm"), test_kdf());
    b.restore_vault_in_folder(
        &folder_as(&scratch_a, 0x32),
        SecretString::new(code.expose_secret().to_owned()),
        SecretString::new(JOINED_PASSWORD.to_owned()),
    )
    .await
    .expect("b restores in the folder");
    assert_eq!(
        backend_a.list_headers().await.expect("list").len(),
        1,
        "b's header is in the folder; its successor is published by the next pass"
    );

    let pass = b
        .folder_sync_pass(&folder_as(&scratch_a, 0x32))
        .await
        .expect("b's pass");
    assert!(pass.header.refused.is_empty(), "every header verifies");
    assert_eq!(
        backend_a.list_headers().await.expect("list").len(),
        2,
        "the successor is published now"
    );
    let seen_by_a = a
        .folder_header_sync(&backend_a)
        .await
        .expect("a sees the folder");
    assert_eq!(
        seen_by_a.selected, pass.header.selected,
        "both devices select the same header"
    );
    assert!(seen_by_a.refused.is_empty());
}

#[tokio::test]
async fn a_plain_restore_names_the_header_this_device_published_so_the_folder_keeps_one_leaf() {
    // ADR 0011, D3: the device publishes a header newer than its backup, then restores from that backup. The restored
    // header names the published header too. Without that, the folder would hold two leaves of this device's writer,
    // and every device would refuse to sync until someone restored in the folder.
    let scratch = Scratch::new("plain-restore-one-leaf");
    let (a, code) = unlocked_with_code(&scratch);
    let backend = folder(&scratch);
    let backup = scratch.path().join("backup.betterm");
    std::fs::copy(scratch.path().join("vault.betterm"), &backup).expect("the backup");
    a.folder_header_sync(&backend)
        .await
        .expect("the backup's header is published");

    // A restore in place makes a successor of the backup's header. The device publishes it, so it is newer than the backup.
    a.restore_vault(
        SecretString::new(code.expose_secret().to_owned()),
        SecretString::new(JOINED_PASSWORD.to_owned()),
    )
    .expect("the restore in place runs");
    a.folder_header_sync(&backend)
        .await
        .expect("the newer header is published");
    let before = backend.list_headers().await.expect("list");
    assert_eq!(before.len(), 2);

    a.lock_vault();
    std::fs::copy(&backup, scratch.path().join("vault.betterm")).expect("the backup is put back");
    a.restore_vault(
        SecretString::new(code.expose_secret().to_owned()),
        SecretString::new(JOINED_PASSWORD.to_owned()),
    )
    .expect("the plain restore runs");

    let pass = a
        .folder_sync_pass(&backend)
        .await
        .expect("the folder shows one leaf of this writer, so the pass does not refuse it");
    assert!(pass.header.refused.is_empty(), "every header verifies");
    let after = backend.list_headers().await.expect("list");
    assert_eq!(after.len(), 3, "the restored header is published");
    let selected = pass.header.selected.expect("a header is selected");
    assert!(
        !before.contains(&selected),
        "the restored header is the one selected"
    );
}

fn code_secret(code: &RecoveryCode) -> SecretString {
    SecretString::new(code.expose_secret().to_owned())
}

fn joined_secret() -> SecretString {
    SecretString::new(JOINED_PASSWORD.to_owned())
}

#[tokio::test]
async fn a_plain_restore_before_any_publish_still_lets_a_device_join_the_folder() {
    // ADR 0011, D3: device A restores in place before any folder pass, so the header it replaces was never published. The
    // copy kept in the pending file is published first. Without it, the successor would name a parent that no device can
    // fetch, and a joining device would stop with vault-integrity.
    let scratch_a = Scratch::new("pending-join-a");
    let (a, code) = unlocked_with_code(&scratch_a);
    a.restore_vault(code_secret(&code), joined_secret())
        .expect("a restores before any pass");
    a.folder_sync_pass(&folder_as(&scratch_a, 0x31))
        .await
        .expect("a publishes");

    let scratch_b = Scratch::new("pending-join-b");
    let b = Betterm::with_test_vault(scratch_b.path().join("vault.betterm"), test_kdf());
    b.join_folder_vault(
        &folder_as(&scratch_a, 0x32),
        code_secret(&code),
        joined_secret(),
    )
    .await
    .expect("b joins from the folder");
    let pass = b
        .folder_sync_pass(&folder_as(&scratch_a, 0x32))
        .await
        .expect("b's pass");
    assert!(pass.header.refused.is_empty(), "every header verifies");
    assert!(pass.header.selected.is_some(), "b selects a header");
}

#[tokio::test]
async fn a_restore_in_the_folder_is_recorded_so_a_later_plain_restore_keeps_one_leaf() {
    // ADR 0011, D3: the device restores in the folder, which publishes the header it replaces. It then puts its backup back
    // and restores plainly before any pass. The plain restore names the header published last, so the folder keeps one
    // leaf of this writer. Without the record, the plain restore would name an older header, and the folder would hold two
    // leaves of this writer.
    let scratch = Scratch::new("restore-in-folder-record");
    let (a, code) = unlocked_with_code(&scratch);
    let backend = folder(&scratch);
    let backup = scratch.path().join("backup.betterm");
    std::fs::copy(scratch.path().join("vault.betterm"), &backup).expect("the backup");
    a.folder_sync_pass(&backend)
        .await
        .expect("the backup's header is published");

    a.restore_vault(code_secret(&code), joined_secret())
        .expect("a restore in place");
    a.restore_vault_in_folder(&backend, code_secret(&code), joined_secret())
        .await
        .expect("a restore in the folder");

    a.lock_vault();
    std::fs::copy(&backup, scratch.path().join("vault.betterm")).expect("the backup is put back");
    a.restore_vault(code_secret(&code), joined_secret())
        .expect("a plain restore of the backup");

    let pass = a
        .folder_sync_pass(&backend)
        .await
        .expect("the folder shows one leaf of this writer");
    assert!(pass.header.refused.is_empty(), "every header verifies");
}

/// The sequence of a manifest file, from its name `manifest-<sequence>-<writer>`.
fn manifest_sequence(path: &std::path::Path) -> u64 {
    path.file_name()
        .and_then(|name| name.to_str())
        .and_then(|name| name.split('-').nth(1))
        .and_then(|sequence| sequence.parse().ok())
        .unwrap_or(0)
}

#[tokio::test]
async fn a_folder_that_lost_its_newest_manifest_still_syncs() {
    // ADR 0011, D8: no rollback mark. A folder that no longer shows the newest manifest is read as it is. The device writes
    // at the sequence the folder shows, and the pass goes on.
    let scratch = Scratch::new("manifest-rollback");
    let a = unlocked(&scratch);
    let backend = folder(&scratch);
    a.add_host(host("first", 22)).expect("a adds a host");
    a.folder_sync_pass(&backend).await.expect("the first pass");
    a.add_host(host("second", 2222)).expect("a adds a host");
    a.folder_sync_pass(&backend).await.expect("the second pass");

    let manifests = scratch.path().join("folder").join("manifests");
    let newest = std::fs::read_dir(&manifests)
        .expect("the manifests folder")
        .map(|entry| entry.expect("the entry").path())
        .max_by_key(|path| manifest_sequence(path))
        .expect("a manifest");
    std::fs::remove_file(&newest).expect("the newest manifest is removed");

    a.add_host(host("third", 2223)).expect("a adds a host");
    let pass = a
        .folder_sync_pass(&backend)
        .await
        .expect("the pass goes on");
    assert_eq!(pass.manifest.refused, 0, "the remaining manifests verify");
    assert!(
        pass.manifest.written.is_some(),
        "the device writes its manifest"
    );
}

#[tokio::test]
async fn a_stalled_share_fails_a_public_call_at_the_deadline_and_frees_the_gate() {
    // ADR 0011, D12: a folder that stops answering cannot hold the folder gate. A public call gives up at the deadline, and
    // the next call runs.
    let scratch = Scratch::new("deadline-public");
    let mut betterm = unlocked(&scratch).with_pass_deadline(Duration::from_millis(150));
    let error = betterm
        .folder_sync_pass(&Stalled)
        .await
        .expect_err("the stalled share is cut");
    assert_eq!(error.code(), ErrorCode::Unreachable);

    // The real folder is read after the cut, and a slow machine can need longer than the short deadline for that read.
    betterm.set_pass_deadline(Duration::from_secs(60));
    betterm
        .folder_sync_pass(&folder(&scratch))
        .await
        .expect("the gate is free after the cut");
}

#[tokio::test]
async fn a_missing_count_survives_a_restart_of_the_device() {
    // ADR 0011, D14 and ADR 0007, item 21: the first-missing time is kept beside the vault file, so a device that restarts
    // keeps the count it had. The 24-hour limit is then reached on the same clock as before the restart.
    const DAY: u64 = 86_400;
    let t0: u64 = 2_000_000;
    let scratch_a = Scratch::new("missing-restart-a");
    let a = unlocked(&scratch_a);
    a.add_host(host("first", 22)).expect("a adds a host");
    let backend_a = folder_as(&scratch_a, 0x31);
    a.folder_sync_pass(&backend_a)
        .await
        .expect("a's first pass");

    let scratch_b = Scratch::new("missing-restart-b");
    std::fs::copy(
        scratch_a.path().join("vault.betterm"),
        scratch_b.path().join("vault.betterm"),
    )
    .expect("copy the vault");
    let b = Betterm::with_test_vault(scratch_b.path().join("vault.betterm"), test_kdf());
    b.unlock_vault(SecretString::new(PASSWORD.to_owned()))
        .expect("b unlocks the copy");
    let backend_b = folder_as(&scratch_a, 0x32);

    a.add_host(host("second", 2222))
        .expect("a adds a second host");
    a.folder_manifest_sync(&backend_a)
        .await
        .expect("the manifest reaches the folder, the record does not");

    let first = b
        .folder_manifest_sync_at(&backend_b, t0)
        .await
        .expect("b checks");
    assert_eq!((first.missing, first.expired.len()), (1, 0));
    drop(b);

    let restarted = Betterm::with_test_vault(scratch_b.path().join("vault.betterm"), test_kdf());
    restarted
        .unlock_vault(SecretString::new(PASSWORD.to_owned()))
        .expect("b restarts and unlocks");
    let day = restarted
        .folder_manifest_sync_at(&backend_b, t0 + DAY)
        .await
        .expect("b checks after a day, after the restart");
    assert_eq!(day.expired.len(), 1, "the count started before the restart");
}

#[test]
fn the_pass_deadline_is_the_value_adr_0011_d12_names() {
    // A change of the deadline is a change of D12 and of ARCHITECTURE section 10, so this test fails with it.
    assert_eq!(super::folder_timer::PASS_DEADLINE, Duration::from_secs(120));
}

#[tokio::test]
async fn a_folder_this_device_switches_to_gets_the_chain_it_published() {
    // ADR 0011, D13: the device publishes in one folder, restores in place, and then syncs with another folder. The successor
    // names a header that only the first folder holds, so the second folder gets the stored chain. A device that joins the
    // second folder then selects a header.
    let scratch_a = Scratch::new("switch-a");
    let (a, code) = unlocked_with_code(&scratch_a);
    let first = folder_as(&scratch_a, 0x31);
    a.folder_sync_pass(&first)
        .await
        .expect("the genesis header is published to the first folder");
    a.restore_vault(code_secret(&code), joined_secret())
        .expect("a restores in place");
    a.folder_sync_pass(&first)
        .await
        .expect("the successor is published to the first folder");

    std::fs::create_dir_all(scratch_a.path().join("second")).expect("the second folder");
    let second_a = FileBackend::new(
        scratch_a.path().join("second"),
        WriterId::from_bytes([0x31; 16]),
    );
    a.folder_sync_pass(&second_a)
        .await
        .expect("the second folder gets the chain");

    let scratch_b = Scratch::new("switch-b");
    let b = Betterm::with_test_vault(scratch_b.path().join("vault.betterm"), test_kdf());
    let second_b = FileBackend::new(
        scratch_a.path().join("second"),
        WriterId::from_bytes([0x32; 16]),
    );
    b.join_folder_vault(&second_b, code_secret(&code), joined_secret())
        .await
        .expect("b joins the second folder");
    let pass = b
        .folder_sync_pass(&second_b)
        .await
        .expect("b's pass in the second folder");
    assert!(pass.header.selected.is_some(), "b selects a header");
}

#[tokio::test]
async fn a_stalled_share_cuts_a_join_before_the_vault_file_is_written() {
    // ADR 0011, D12: the folder steps of a join run under the deadline, and the local step does not start after a cut, so a cut
    // join writes no file.
    let scratch = Scratch::new("join-deadline");
    let (a, code) = unlocked_with_code(&scratch);
    a.folder_sync_pass(&folder_as(&scratch, 0x31))
        .await
        .expect("a publishes");

    let scratch_b = Scratch::new("join-deadline-b");
    let b = Betterm::with_test_vault(scratch_b.path().join("vault.betterm"), test_kdf())
        .with_pass_deadline(Duration::from_millis(150));
    let error = b
        .join_folder_vault(&Stalled, code_secret(&code), joined_secret())
        .await
        .expect_err("the stalled share is cut");
    assert_eq!(error.code(), ErrorCode::Unreachable);
    assert!(
        !scratch_b.path().join("vault.betterm").exists(),
        "a cut join writes no file"
    );
}

#[tokio::test]
async fn a_device_that_joins_and_switches_folder_gives_the_joined_chain_to_the_new_folder() {
    // ADR 0011, D13: a device joins folder F1, then syncs with an empty folder F2. Its successor names the leaves it verified in
    // F1, so F2 must get those leaves as well. A third device that joins F2 then selects a header.
    let scratch_a = Scratch::new("join-switch-a");
    let (a, code) = unlocked_with_code(&scratch_a);
    a.folder_sync_pass(&folder_as(&scratch_a, 0x31))
        .await
        .expect("a publishes its genesis header to F1");

    let scratch_b = Scratch::new("join-switch-b");
    let b = Betterm::with_test_vault(scratch_b.path().join("vault.betterm"), test_kdf());
    b.join_folder_vault(
        &folder_as(&scratch_a, 0x32),
        code_secret(&code),
        joined_secret(),
    )
    .await
    .expect("b joins F1");

    std::fs::create_dir_all(scratch_b.path().join("second")).expect("the second folder");
    let second_b = FileBackend::new(
        scratch_b.path().join("second"),
        WriterId::from_bytes([0x32; 16]),
    );
    b.folder_sync_pass(&second_b)
        .await
        .expect("b's pass in the second folder");

    let scratch_c = Scratch::new("join-switch-c");
    let c = Betterm::with_test_vault(scratch_c.path().join("vault.betterm"), test_kdf());
    let second_c = FileBackend::new(
        scratch_b.path().join("second"),
        WriterId::from_bytes([0x33; 16]),
    );
    c.join_folder_vault(&second_c, code_secret(&code), joined_secret())
        .await
        .expect("c joins the second folder, which holds the chain");
    let pass = c.folder_sync_pass(&second_c).await.expect("c's pass");
    assert!(pass.header.selected.is_some(), "c selects a header");
}

#[test]
fn a_stored_parent_comes_before_the_header_that_names_it() {
    // ADR 0011, D13: the order of the store file does not decide the order of the puts. Each stored header comes after the
    // stored headers it names as parents.
    let scratch = Scratch::new("chain-order");
    let (a, code) = unlocked_with_code(&scratch);
    let path = scratch.path().join("vault.betterm");
    let (genesis, genesis_bytes) =
        betterm_vault::Vault::folder_header_of_file(&path, &code_secret(&code))
            .expect("the genesis header");
    a.restore_vault(code_secret(&code), joined_secret())
        .expect("a restores in place");
    let (successor, successor_bytes) =
        betterm_vault::Vault::folder_header_of_file(&path, &code_secret(&code))
            .expect("the successor header");

    let ordered = super::folder_pending::chain_order(vec![
        (successor, successor_bytes.clone()),
        (genesis, genesis_bytes.clone()),
    ]);
    assert_eq!(
        ordered,
        vec![(genesis, genesis_bytes), (successor, successor_bytes)]
    );
}

#[test]
fn a_damaged_store_line_is_kept_when_the_store_is_written() {
    // ADR 0011, D13: a line that does not hold a header of this vault is not used, and a write keeps it in the file.
    let scratch = Scratch::new("damaged-store-line");
    let (a, code) = unlocked_with_code(&scratch);
    let store = scratch.path().join("vault.betterm.pending");
    let damaged = "00112233445566778899aabbccddeeff not-a-header";
    std::fs::write(&store, format!("{damaged}\n")).expect("a damaged line");

    a.restore_vault(code_secret(&code), joined_secret())
        .expect("a restores in place, which stores the replaced header");

    let text = std::fs::read_to_string(&store).expect("the store");
    assert!(text.contains(damaged), "the damaged line is kept");
    assert!(
        text.lines().count() >= 2,
        "the replaced header is stored too"
    );
}

#[tokio::test]
async fn a_cycle_reports_its_outcome_before_the_idle_wait() {
    let scratch = Scratch::new("timer-report");
    let betterm = unlocked(&scratch);
    let backend = folder(&scratch);
    let mut timer = FolderSyncTimer::new(FAST, IDLE, 7);

    let started = Instant::now();
    let mut reported: Option<(bool, Duration)> = None;
    let outcome = timer
        .cycle_reporting(&betterm, &backend, |result| {
            reported = Some((result.is_ok(), started.elapsed()));
        })
        .await;
    let total = started.elapsed();
    let (ok, at) = reported.expect("the report ran");
    assert!(ok && outcome.is_ok(), "the pass succeeded and was reported");
    assert!(
        total.saturating_sub(at) >= IDLE - Duration::from_millis(100),
        "the report came at {at:?}, before the idle wait that ends the {total:?} cycle"
    );
}

#[tokio::test]
async fn a_cycle_without_a_sync_folder_reports_unreachable_and_retries_after_a_short_wait() {
    let scratch = Scratch::new("timer-no-folder");
    let betterm = unlocked(&scratch);
    let mut timer = FolderSyncTimer::new(FAST, IDLE, 7);

    let started = Instant::now();
    let mut reported: Option<ErrorCode> = None;
    let outcome = betterm
        .sync_cycle(&mut timer, |result| {
            reported = result.as_ref().err().map(|error| error.code());
        })
        .await;
    let waited = started.elapsed();
    assert_eq!(
        outcome.err().map(|e| e.code()),
        Some(ErrorCode::Unreachable)
    );
    assert_eq!(reported, Some(ErrorCode::Unreachable));
    assert!(
        waited >= Duration::from_millis(100) && waited < IDLE,
        "a missing folder waits for the retry, not the idle interval: {waited:?}"
    );
}
