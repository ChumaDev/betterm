//! SFTP sessions, held in memory by id. Each open session is one betterm-sftp client on its own SSH connection.
//!
//! The table is generic over [`SftpBackend`], so its tests run with a stub client and need no network. The real
//! client is [`betterm_sftp::SftpClient`]. Opening a session takes host options and a verifier, so it lives in the
//! facade, which owns the host store and the known hosts.

use std::future::Future;

use betterm_sftp::{SftpClient, SftpEntry, SftpError};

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

mod sessions;
#[cfg(test)]
mod tests;
mod views;

pub(crate) use sessions::SftpSessions;
pub use views::{SftpEntryView, SftpKind};
