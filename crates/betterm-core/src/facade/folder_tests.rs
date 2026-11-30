//! Header sync against a folder, through the facade (ADR 0011, D3, D4 and D10): the open vault stores its header, a
//! repeat is a no-op, a header that does not verify is refused, and a locked vault does not sync.

use betterm_secret::SecretString;
use betterm_sync::{FileBackend, HeaderId, SyncBackend};

use super::Betterm;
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
    FileBackend::new(scratch.path().join("folder"))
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
