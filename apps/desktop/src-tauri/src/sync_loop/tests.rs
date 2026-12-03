#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::Path;
use std::sync::mpsc;
use std::time::Duration;

use betterm_core::{Betterm, SecretString};
use serde_json::Value;
use tauri::test::{MockRuntime, mock_builder, mock_context, noop_assets};
use tauri::{App, Listener, Manager};

use super::{SYNC_STATUS_EVENT, SyncLoop};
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

#[test]
fn an_automatic_pass_runs_on_the_folder_and_reports_through_the_event_and_the_status() {
    // The whole path: the loop starts, a real pass runs against a folder on disk, its outcome is sent as the event, and
    // the same outcome is kept for a screen that opens later.
    let scratch = Scratch::new("end-to-end");
    let folder = scratch.path().join("share");
    std::fs::create_dir_all(&folder).expect("the folder is created");
    let app = app_with(open_vault(&scratch, Some(&folder)), SyncLoop::new());

    let (sender, received) = mpsc::channel::<Value>();
    app.listen(SYNC_STATUS_EVENT, move |event| {
        let payload: Value = serde_json::from_str(event.payload()).expect("a JSON payload");
        let _ = sender.send(payload);
    });

    let sync = app.state::<SyncLoop>();
    sync.restart(app.handle());
    let reported = received
        .recv_timeout(Duration::from_secs(20))
        .expect("the first automatic pass reports its outcome");
    sync.stop();

    assert_eq!(
        reported["error"],
        Value::Null,
        "the pass succeeds: {reported}"
    );
    assert!(
        reported["pass"].is_object(),
        "a pass result is sent: {reported}"
    );
    let kept = sync
        .last_status()
        .expect("the outcome is kept for a later screen");
    assert_eq!(serde_json::to_value(kept).ok(), Some(reported));
}
