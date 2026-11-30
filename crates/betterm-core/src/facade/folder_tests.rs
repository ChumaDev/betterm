//! Header sync against a folder, through the facade (ADR 0011, D3, D4 and D10): the open vault stores its header, a
//! repeat is a no-op, a header that does not verify is refused, and a locked vault does not sync.

use betterm_secret::SecretString;
use betterm_sync::{FileBackend, HeaderId, SyncBackend};

use super::Betterm;
use crate::error::ErrorCode;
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
