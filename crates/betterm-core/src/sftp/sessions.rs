//! The table of open SFTP sessions, by id. Generic over the client, so its tests run with a stub.

use core::fmt;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use uuid::Uuid;

use super::SftpBackend;
use super::views::SftpEntryView;
use crate::error::{CoreError, ErrorCode};
use crate::session::locked;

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
    /// Stores an open client and returns the id of its session, when `open` says the vault is still open. The check
    /// runs under the table lock, so a lock that drains the table either sees this session or refuses it. A refused
    /// client is handed back for the caller to close.
    pub(crate) fn insert_while(&self, client: B, open: impl FnOnce() -> bool) -> Result<String, B> {
        let mut table = locked(&self.table);
        if !open() {
            return Err(client);
        }
        let id = Uuid::now_v7();
        table.insert(id, Arc::new(client));
        Ok(id.to_string())
    }

    /// Removes every open session and returns its client. The caller closes them without holding the table.
    pub(crate) fn drain(&self) -> Vec<Arc<B>> {
        locked(&self.table)
            .drain()
            .map(|(_, client)| client)
            .collect()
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
