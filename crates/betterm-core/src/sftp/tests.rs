//! Tests of the SFTP table with a stub client. They need no network.

use std::sync::atomic::{AtomicUsize, Ordering};

use betterm_sftp::SftpError;
use betterm_ssh::SshError;
use serde_json::json;

use super::*;
use crate::error::ErrorCode;
use crate::session::locked;
use betterm_sftp::EntryKind;
use std::sync::{Arc, Mutex};
use uuid::Uuid;

/// The state of a stub client. The test keeps a handle to it, so it can read the calls after the table took
/// the client.
#[derive(Default)]
struct State {
    calls: Mutex<Vec<String>>,
    fail_with: Mutex<Option<SftpError>>,
    closes: AtomicUsize,
}

/// A client that records each call by name and its path arguments, and returns canned answers. A failure set
/// in the state is returned by every operation.
#[derive(Clone, Default)]
struct Stub {
    state: Arc<State>,
}

impl Stub {
    fn record(&self, call: String) {
        locked(&self.state.calls).push(call);
    }

    fn outcome(&self) -> Result<(), SftpError> {
        match locked(&self.state.fail_with).clone() {
            Some(error) => Err(error),
            None => Ok(()),
        }
    }

    fn fail_with(&self, error: SftpError) {
        *locked(&self.state.fail_with) = Some(error);
    }

    fn calls(&self) -> Vec<String> {
        locked(&self.state.calls).clone()
    }

    fn closes(&self) -> usize {
        self.state.closes.load(Ordering::SeqCst)
    }
}

impl SftpBackend for Stub {
    async fn home(&self) -> Result<String, SftpError> {
        self.record("home".to_owned());
        self.outcome().map(|()| "/home/unit".to_owned())
    }

    async fn list(&self, path: &str) -> Result<Vec<SftpEntry>, SftpError> {
        self.record(format!("list {path}"));
        self.outcome()?;
        Ok(vec![
            SftpEntry {
                name: "docs".to_owned(),
                path: "/srv/docs".to_owned(),
                kind: EntryKind::Dir,
                size: None,
                modified_ms: Some(2_000),
            },
            SftpEntry {
                name: "a.txt".to_owned(),
                path: "/srv/a.txt".to_owned(),
                kind: EntryKind::File,
                size: Some(12),
                modified_ms: None,
            },
        ])
    }

    async fn download(&self, remote: &str, local: &str) -> Result<(), SftpError> {
        self.record(format!("download {remote} {local}"));
        self.outcome()
    }

    async fn upload(&self, local: &str, remote: &str) -> Result<(), SftpError> {
        self.record(format!("upload {local} {remote}"));
        self.outcome()
    }

    async fn mkdir(&self, path: &str) -> Result<(), SftpError> {
        self.record(format!("mkdir {path}"));
        self.outcome()
    }

    async fn remove(&self, path: &str, is_dir: bool) -> Result<(), SftpError> {
        self.record(format!("remove {path} {is_dir}"));
        self.outcome()
    }

    async fn rename(&self, from: &str, to: &str) -> Result<(), SftpError> {
        self.record(format!("rename {from} {to}"));
        self.outcome()
    }

    async fn close(&self) -> Result<(), SftpError> {
        self.state.closes.fetch_add(1, Ordering::SeqCst);
        self.outcome()
    }
}

/// A table with one open stub session. The test keeps a handle to the stub's state.
fn sessions_with_one_stub() -> (SftpSessions<Stub>, String, Stub) {
    let stub = Stub::default();
    let sessions = SftpSessions::default();
    let id = sessions
        .insert_while(stub.clone(), || true)
        .ok()
        .expect("the open check passes");
    (sessions, id, stub)
}

#[test]
fn a_client_offered_while_the_vault_is_locked_is_handed_back_and_not_stored() {
    let sessions: SftpSessions<Stub> = SftpSessions::default();
    assert!(sessions.insert_while(Stub::default(), || false).is_err());
    assert!(sessions.drain().is_empty(), "nothing is stored");
}

#[test]
fn a_drain_takes_every_open_client_out_of_the_table() {
    let sessions: SftpSessions<Stub> = SftpSessions::default();
    assert!(sessions.insert_while(Stub::default(), || true).is_ok());
    assert!(sessions.insert_while(Stub::default(), || true).is_ok());
    assert_eq!(sessions.drain().len(), 2);
    assert!(
        sessions.drain().is_empty(),
        "the table is empty after the drain"
    );
}

#[tokio::test]
async fn a_listing_is_returned_as_contract_views() {
    let (sessions, id, _stub) = sessions_with_one_stub();
    let entries = sessions
        .list(&id, "/srv")
        .await
        .expect("the session is open");
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].kind, SftpKind::Dir);
    assert_eq!(entries[1].size, Some(12));
    let value = serde_json::to_value(&entries[0]).expect("serializes");
    assert_eq!(
        value,
        json!({ "name": "docs", "path": "/srv/docs", "kind": "dir", "size": null, "modifiedMs": 2000 })
    );
}

#[test]
fn every_entry_kind_serializes_as_its_contract_string() {
    for (kind, text) in [
        (EntryKind::Dir, "dir"),
        (EntryKind::File, "file"),
        (EntryKind::Link, "link"),
        (EntryKind::Other, "other"),
    ] {
        assert_eq!(
            serde_json::to_value(SftpKind::from(kind)).expect("serializes"),
            json!(text)
        );
    }
}

#[tokio::test]
async fn each_operation_passes_its_paths_to_the_client() {
    let (sessions, id, stub) = sessions_with_one_stub();
    assert_eq!(sessions.home(&id).await.expect("open"), "/home/unit");
    sessions.download(&id, "/r/a", "/l/a").await.expect("open");
    sessions.upload(&id, "/l/b", "/r/b").await.expect("open");
    sessions.mkdir(&id, "/r/dir").await.expect("open");
    sessions.remove(&id, "/r/dir", true).await.expect("open");
    sessions.rename(&id, "/r/x", "/r/y").await.expect("open");
    assert_eq!(
        stub.calls(),
        vec![
            "home",
            "download /r/a /l/a",
            "upload /l/b /r/b",
            "mkdir /r/dir",
            "remove /r/dir true",
            "rename /r/x /r/y",
        ]
    );
}

#[tokio::test]
async fn an_unknown_or_malformed_id_is_sftp_closed_for_every_operation() {
    let sessions: SftpSessions<Stub> = SftpSessions::default();
    for id in ["not-a-uuid", &Uuid::nil().to_string()] {
        let errors = [
            sessions.home(id).await.expect_err("no session"),
            sessions.list(id, "/").await.expect_err("no session"),
            sessions
                .download(id, "/a", "/b")
                .await
                .expect_err("no session"),
            sessions
                .upload(id, "/a", "/b")
                .await
                .expect_err("no session"),
            sessions.mkdir(id, "/a").await.expect_err("no session"),
            sessions
                .remove(id, "/a", false)
                .await
                .expect_err("no session"),
            sessions
                .rename(id, "/a", "/b")
                .await
                .expect_err("no session"),
            sessions.close(id).await.expect_err("no session"),
        ];
        for error in errors {
            assert_eq!(error.code(), ErrorCode::SftpClosed);
            assert_eq!(error.detail(), None);
        }
    }
}

#[tokio::test]
async fn a_closed_session_is_sftp_closed_and_the_client_is_closed_once() {
    let (sessions, id, stub) = sessions_with_one_stub();
    sessions.close(&id).await.expect("the first close succeeds");
    assert_eq!(stub.closes(), 1);

    let after = sessions
        .list(&id, "/")
        .await
        .expect_err("the session is closed");
    assert_eq!(after.code(), ErrorCode::SftpClosed);
    let again = sessions
        .close(&id)
        .await
        .expect_err("a second close finds nothing");
    assert_eq!(again.code(), ErrorCode::SftpClosed);
    assert_eq!(stub.closes(), 1);
}

#[tokio::test]
async fn a_failed_close_still_removes_the_session() {
    let (sessions, id, stub) = sessions_with_one_stub();
    stub.fail_with(SftpError::Closed);
    let error = sessions.close(&id).await.expect_err("the close failed");
    assert_eq!(error.code(), ErrorCode::SftpClosed);
    let after = sessions.home(&id).await.expect_err("the session is gone");
    assert_eq!(after.code(), ErrorCode::SftpClosed);
}

#[tokio::test]
async fn every_client_error_reaches_its_contract_code_with_no_detail() {
    let cases = [
        (SftpError::NotFound, "not-found"),
        (SftpError::PathExists, "path-exists"),
        (SftpError::PermissionDenied, "permission-denied"),
        (SftpError::Closed, "sftp-closed"),
        (SftpError::InvalidPath, "invalid-path"),
        (SftpError::Failed("a fixed phrase"), "sftp-failed"),
    ];
    for (failure, code) in cases {
        let (sessions, id, stub) = sessions_with_one_stub();
        stub.fail_with(failure);
        let error = sessions
            .mkdir(&id, "/a")
            .await
            .expect_err("the client fails");
        assert_eq!(error.code().as_str(), code);
        assert_eq!(error.detail(), None);
    }
}

#[tokio::test]
async fn an_ssh_error_from_the_client_keeps_its_mapping() {
    let (sessions, id, stub) = sessions_with_one_stub();
    stub.fail_with(SftpError::Ssh(SshError::AuthFailed));
    let error = sessions.home(&id).await.expect_err("the client fails");
    assert_eq!(error.code(), ErrorCode::AuthFailed);
}

#[test]
fn the_session_table_and_its_operations_are_shareable_and_send() {
    fn assert_send_sync<T: Send + Sync>() {}
    fn assert_send<T: Send>(_future: &T) {}
    assert_send_sync::<SftpSessions<Stub>>();
    let sessions: SftpSessions<Stub> = SftpSessions::default();
    // The futures run on the Tauri runtime, so they must be `Send`.
    assert_send(&sessions.list("id", "/"));
    assert_send(&sessions.close("id"));
}

#[test]
fn a_listing_entry_debug_view_shows_no_name_or_path() {
    let view = SftpEntryView::from(&SftpEntry {
        name: "secret-name.txt".to_owned(),
        path: "/private/secret-name.txt".to_owned(),
        kind: EntryKind::File,
        size: Some(1),
        modified_ms: None,
    });
    let rendered = format!("{view:?}");
    assert!(!rendered.contains("secret-name"));
    assert!(!rendered.contains("/private"));
}
