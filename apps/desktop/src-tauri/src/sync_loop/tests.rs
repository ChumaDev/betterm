#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::Path;

use betterm_core::{Betterm, SecretString};
use tauri::test::{MockRuntime, mock_builder, mock_context, noop_assets};
use tauri::{App, Manager};

use super::SyncLoop;
use crate::test_support::Scratch;

/// A test app with `core` and `sync` managed. Its own handle is what the loop takes.
fn app_with(core: Betterm, sync: SyncLoop) -> App<MockRuntime> {
    mock_builder()
        .manage(core)
        .manage(sync)
        .build(mock_context(noop_assets()))
        .expect("the test app builds")
}

/// A vault created and left open in `scratch`, with `folder` set as the sync folder when one is given.
fn open_vault(scratch: &Scratch, folder: Option<&Path>) -> Betterm {
    let core = Betterm::with_vault_path(scratch.path().join("betterm.vault"));
    core.create_vault(SecretString::new("correct horse battery".to_owned()))
        .expect("the test vault is created");
    if let Some(folder) = folder {
        core.set_sync_folder(folder).expect("the folder is set");
    }
    core
}

#[test]
fn a_detached_loop_never_starts_even_with_an_open_vault_and_a_folder() {
    let scratch = Scratch::new("detached");
    let app = app_with(
        open_vault(&scratch, Some(&scratch.path().join("share"))),
        SyncLoop::detached(),
    );
    let sync = app.state::<SyncLoop>();
    sync.restart(app.handle());
    assert!(sync.slot().is_none());
}

#[test]
fn a_loop_does_not_start_without_an_open_vault_or_a_sync_folder() {
    let scratch = Scratch::new("closed");
    // No vault file at all: the vault is absent.
    let absent = app_with(
        Betterm::with_vault_path(scratch.path().join("betterm.vault")),
        SyncLoop::new(),
    );
    absent.state::<SyncLoop>().restart(absent.handle());
    assert!(absent.state::<SyncLoop>().slot().is_none());

    // An open vault with no sync folder set: nothing to sync, so nothing runs and nothing retries.
    let no_folder = app_with(open_vault(&scratch, None), SyncLoop::new());
    no_folder.state::<SyncLoop>().restart(no_folder.handle());
    assert!(no_folder.state::<SyncLoop>().slot().is_none());
}

#[test]
fn a_loop_starts_for_an_open_vault_with_a_folder_and_stops_on_request() {
    let scratch = Scratch::new("running");
    let app = app_with(
        open_vault(&scratch, Some(&scratch.path().join("share"))),
        SyncLoop::new(),
    );
    let sync = app.state::<SyncLoop>();
    sync.restart(app.handle());
    assert!(
        sync.slot().is_some(),
        "the loop starts with an open vault and a folder"
    );

    sync.stop();
    assert!(sync.slot().is_none(), "a stop clears the task");

    // A restart after a stop replaces the old task, so there is never more than one.
    sync.restart(app.handle());
    sync.restart(app.handle());
    assert!(sync.slot().is_some());
    sync.stop();
    assert!(sync.slot().is_none());
}
