//! SFTP sessions, held in memory by id. Each open session is one betterm-sftp client on its own SSH connection.
//!
//! The table is generic over [`SftpBackend`], so its tests run with a stub client and need no network. The real
//! client is [`betterm_sftp::SftpClient`]. Opening a session takes host options and a verifier, so it lives in the
//! facade, which owns the host store and the known hosts.

use core::fmt;
use std::collections::HashMap;
use std::future::Future;
use std::sync::{Arc, Mutex};

use betterm_sftp::{EntryKind, SftpClient, SftpEntry, SftpError};
use serde::Serialize;
use uuid::Uuid;

use crate::error::{CoreError, ErrorCode};
use crate::session::locked;

/// The operations the core needs from one SFTP client. [`SftpClient`] implements it. The tests implement it with a
/// stub.
pub(crate) trait SftpBackend: Send + Sync + 'static {
    /// The login folder of the session.
    fn home(&self) -> impl Future<Output = Result<String, SftpError>> + Send;
    /// The entries of a folder.
    fn list(&self, path: &str) -> impl Future<Output = Result<Vec<SftpEntry>, SftpError>> + Send;
    /// Copies a remote file to a local path.
    fn download(
        &self,
        remote: &str,
        local: &str,
    ) -> impl Future<Output = Result<(), SftpError>> + Send;
    /// Copies a local file to a remote path.
    fn upload(
        &self,
        local: &str,
        remote: &str,
    ) -> impl Future<Output = Result<(), SftpError>> + Send;
    /// Creates a folder.
    fn mkdir(&self, path: &str) -> impl Future<Output = Result<(), SftpError>> + Send;
    /// Removes a file, or a folder when `is_dir` is true.
    fn remove(
        &self,
        path: &str,
        is_dir: bool,
    ) -> impl Future<Output = Result<(), SftpError>> + Send;
    /// Renames or moves a path.
    fn rename(&self, from: &str, to: &str) -> impl Future<Output = Result<(), SftpError>> + Send;
    /// Closes the session and its connection.
    fn close(&self) -> impl Future<Output = Result<(), SftpError>> + Send;
}

impl SftpBackend for SftpClient {
    fn home(&self) -> impl Future<Output = Result<String, SftpError>> + Send {
        SftpClient::home(self)
    }

    fn list(&self, path: &str) -> impl Future<Output = Result<Vec<SftpEntry>, SftpError>> + Send {
        SftpClient::list(self, path)
    }

    fn download(
        &self,
        remote: &str,
        local: &str,
    ) -> impl Future<Output = Result<(), SftpError>> + Send {
        SftpClient::download(self, remote, local)
    }

    fn upload(
        &self,
        local: &str,
        remote: &str,
    ) -> impl Future<Output = Result<(), SftpError>> + Send {
        SftpClient::upload(self, local, remote)
    }

    fn mkdir(&self, path: &str) -> impl Future<Output = Result<(), SftpError>> + Send {
        SftpClient::mkdir(self, path)
    }

    fn remove(
        &self,
        path: &str,
        is_dir: bool,
    ) -> impl Future<Output = Result<(), SftpError>> + Send {
        SftpClient::remove(self, path, is_dir)
    }

    fn rename(&self, from: &str, to: &str) -> impl Future<Output = Result<(), SftpError>> + Send {
        SftpClient::rename(self, from, to)
    }

    fn close(&self) -> impl Future<Output = Result<(), SftpError>> + Send {
        SftpClient::close(self)
    }
}

/// What a listed entry is, as the contract's `kind`. It serializes as `"dir"`, `"file"`, `"link"` or `"other"`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SftpKind {
    /// A folder.
    Dir,
    /// A regular file.
    File,
    /// A symbolic link.
    Link,
    /// Anything else.
    Other,
}

impl From<EntryKind> for SftpKind {
    fn from(kind: EntryKind) -> Self {
        match kind {
            EntryKind::Dir => Self::Dir,
            EntryKind::File => Self::File,
            EntryKind::Link => Self::Link,
            EntryKind::Other => Self::Other,
        }
    }
}

/// One entry of a folder listing, as the contract's `SftpEntry`. It serializes with camelCase keys.
#[derive(Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SftpEntryView {
    /// The file name, without its folder.
    pub name: String,
    /// The path on the server.
    pub path: String,
    /// What the entry is.
    pub kind: SftpKind,
    /// The size in bytes, when the server reports it.
    pub size: Option<u64>,
    /// The modification time in milliseconds since the Unix epoch, when the server reports it.
    pub modified_ms: Option<u64>,
}

impl fmt::Debug for SftpEntryView {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Names and paths are not printed, so a debug view shows no file name.
        f.debug_struct("SftpEntryView")
            .field("kind", &self.kind)
            .finish_non_exhaustive()
    }
}

impl From<&SftpEntry> for SftpEntryView {
    fn from(entry: &SftpEntry) -> Self {
        Self {
            name: entry.name.clone(),
            path: entry.path.clone(),
            kind: SftpKind::from(entry.kind),
            size: entry.size,
            modified_ms: entry.modified_ms,
        }
    }
}

/// The error for an id that names no open session. A closed session and an unknown id look the same.
fn closed() -> CoreError {
    CoreError::of(ErrorCode::SftpClosed)
}

/// The open SFTP sessions. Each id is a UUID v7 string, as the other ids of the core are.
///
/// The lock is released before any operation awaits, so a session serves calls concurrently and a slow transfer does
/// not hold the table.
pub(crate) struct SftpSessions<B> {
    table: Mutex<HashMap<Uuid, Arc<B>>>,
}

impl<B> Default for SftpSessions<B> {
    fn default() -> Self {
        Self {
            table: Mutex::new(HashMap::new()),
        }
    }
}

impl<B> fmt::Debug for SftpSessions<B> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let count = self.table.lock().map_or(0, |table| table.len());
        f.debug_struct("SftpSessions")
            .field("sessions", &count)
            .finish_non_exhaustive()
    }
}

impl<B: SftpBackend> SftpSessions<B> {
    /// Stores an open client and returns the id of its session.
    pub(crate) fn insert(&self, client: B) -> String {
        let id = Uuid::now_v7();
        locked(&self.table).insert(id, Arc::new(client));
        id.to_string()
    }

    /// The ids of every open session, as strings. Auto-lock closes them all.
    pub(crate) fn ids(&self) -> Vec<String> {
        locked(&self.table).keys().map(Uuid::to_string).collect()
    }

    /// The client of an open session. An id that is not a UUID, or that names no open session, is `sftp-closed`.
    fn get(&self, sftp_id: &str) -> Result<Arc<B>, CoreError> {
        let id = Uuid::parse_str(sftp_id).map_err(|_| closed())?;
        locked(&self.table).get(&id).cloned().ok_or_else(closed)
    }

    /// The login folder of a session.
    pub(crate) async fn home(&self, sftp_id: &str) -> Result<String, CoreError> {
        let client = self.get(sftp_id)?;
        client.home().await.map_err(CoreError::from)
    }

    /// The entries of a folder, in the order the client returns them.
    pub(crate) async fn list(
        &self,
        sftp_id: &str,
        path: &str,
    ) -> Result<Vec<SftpEntryView>, CoreError> {
        let client = self.get(sftp_id)?;
        let entries = client.list(path).await.map_err(CoreError::from)?;
        Ok(entries.iter().map(SftpEntryView::from).collect())
    }

    /// Downloads a remote file to a local path.
    pub(crate) async fn download(
        &self,
        sftp_id: &str,
        remote_path: &str,
        local_path: &str,
    ) -> Result<(), CoreError> {
        let client = self.get(sftp_id)?;
        client
            .download(remote_path, local_path)
            .await
            .map_err(CoreError::from)
    }

    /// Uploads a local file to a remote path.
    pub(crate) async fn upload(
        &self,
        sftp_id: &str,
        local_path: &str,
        remote_path: &str,
    ) -> Result<(), CoreError> {
        let client = self.get(sftp_id)?;
        client
            .upload(local_path, remote_path)
            .await
            .map_err(CoreError::from)
    }

    /// Creates a folder.
    pub(crate) async fn mkdir(&self, sftp_id: &str, path: &str) -> Result<(), CoreError> {
        let client = self.get(sftp_id)?;
        client.mkdir(path).await.map_err(CoreError::from)
    }

    /// Removes a file, or a folder when `is_dir` is true.
    pub(crate) async fn remove(
        &self,
        sftp_id: &str,
        path: &str,
        is_dir: bool,
    ) -> Result<(), CoreError> {
        let client = self.get(sftp_id)?;
        client.remove(path, is_dir).await.map_err(CoreError::from)
    }

    /// Renames or moves a path.
    pub(crate) async fn rename(
        &self,
        sftp_id: &str,
        from_path: &str,
        to_path: &str,
    ) -> Result<(), CoreError> {
        let client = self.get(sftp_id)?;
        client
            .rename(from_path, to_path)
            .await
            .map_err(CoreError::from)
    }

    /// Closes a session and removes it. The session is removed even when the close request fails, so the id is
    /// `sftp-closed` from then on.
    pub(crate) async fn close(&self, sftp_id: &str) -> Result<(), CoreError> {
        let id = Uuid::parse_str(sftp_id).map_err(|_| closed())?;
        let client = locked(&self.table).remove(&id).ok_or_else(closed)?;
        client.close().await.map_err(CoreError::from)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use betterm_sftp::SftpError;
    use betterm_ssh::SshError;
    use serde_json::json;

    use super::*;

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
        let id = sessions.insert(stub.clone());
        (sessions, id, stub)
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
}
