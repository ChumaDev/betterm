use std::ffi::OsString;
use std::fmt;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use betterm_ssh::{ConnectOptions, HostKeyVerifier, SshConnection};
use russh_sftp::client::SftpSession;
use russh_sftp::client::fs::Metadata;
use russh_sftp::protocol::FileType;
use tokio::fs::File as LocalFile;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

use crate::entry::{SftpEntry, kind_of, modified_ms};
use crate::error::{
    MSG_NOT_A_FILE, MSG_TOO_LARGE, SftpError, map_client_error, map_local_io, map_remote_io,
};
use crate::path::check as check_path;

/// The subsystem that carries the SFTP protocol.
const SFTP_SUBSYSTEM: &str = "sftp";
/// The fixed buffer of a transfer. A transfer never holds more than this in memory.
const TRANSFER_BUFFER_BYTES: usize = 64 * 1024;
/// The largest file that a transfer accepts, in either direction.
pub(crate) const TRANSFER_LIMIT_BYTES: u64 = 100 * 1024 * 1024;
/// The suffix of the local file that a download writes before it renames the file into place.
const PARTIAL_SUFFIX: &str = ".betterm-part";

/// An SFTP session on its own SSH connection.
///
/// [`SftpClient::connect`] makes it. Each operation returns one of the [`SftpError`] variants. Operations after
/// [`SftpClient::close`] return [`SftpError::Closed`]. The connection closes when the session closes or drops.
pub struct SftpClient {
    session: SftpSession,
    closed: AtomicBool,
}

impl fmt::Debug for SftpClient {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SftpClient").finish_non_exhaustive()
    }
}

impl SftpClient {
    /// Connects to the host, verifies its key, authenticates, and starts the SFTP subsystem.
    ///
    /// The host key rules are those of [`SshConnection::connect`]. A key that is not trusted returns
    /// [`SftpError::Ssh`] with the host key error, before any credential is sent.
    ///
    /// # Errors
    ///
    /// Returns [`SftpError::Ssh`] when the connection or authentication fails, or when the server refuses the
    /// subsystem. Returns [`SftpError::Closed`] or [`SftpError::Failed`] when the protocol handshake fails.
    pub async fn connect(
        options: ConnectOptions,
        verifier: Arc<dyn HostKeyVerifier>,
    ) -> Result<Self, SftpError> {
        let connection = SshConnection::connect(options, verifier).await?;
        let stream = connection.open_subsystem(SFTP_SUBSYSTEM).await?;
        let session = SftpSession::new(stream).await.map_err(map_client_error)?;
        Ok(Self {
            session,
            closed: AtomicBool::new(false),
        })
    }

    /// Returns the login folder of the session, as the server resolves it.
    ///
    /// # Errors
    ///
    /// Returns [`SftpError::Closed`] after `close`, and [`SftpError::Failed`] when the server cannot resolve it.
    pub async fn home(&self) -> Result<String, SftpError> {
        self.ensure_open()?;
        let path = self
            .session
            .canonicalize(".")
            .await
            .map_err(map_client_error)?;
        Ok(path)
    }

    /// Lists the entries of a folder, sorted by name. The `.` and `..` entries are not listed.
    ///
    /// A name that is not valid UTF-8 comes out with replacement characters, because the russh-sftp default
    /// keeps names as strings. An operation on such a name then reports [`SftpError::NotFound`].
    ///
    /// # Errors
    ///
    /// Returns [`SftpError::InvalidPath`] for an empty path or one with a NUL byte, [`SftpError::NotFound`] when
    /// the folder does not exist, and [`SftpError::PermissionDenied`] when the user may not read it.
    pub async fn list(&self, path: &str) -> Result<Vec<SftpEntry>, SftpError> {
        self.ensure_open()?;
        let path = check_path(path)?;
        let folder = self
            .session
            .read_dir(path)
            .await
            .map_err(map_client_error)?;

        let mut entries = Vec::new();
        for entry in folder {
            let metadata = entry.metadata();
            entries.push(SftpEntry {
                name: entry.file_name(),
                path: entry.path(),
                kind: kind_of(entry.file_type()),
                size: metadata.size,
                modified_ms: modified_ms(metadata.mtime),
            });
        }
        entries.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(entries)
    }

    /// Downloads the remote file `remote` to the local path `local_path`.
    ///
    /// The bytes go to `<local_path>.betterm-part` first. The file replaces `local_path` only after the whole
    /// file arrived, and a failed download removes the partial file. A file larger than 100 MiB is refused.
    ///
    /// # Errors
    ///
    /// Returns [`SftpError::NotFound`] when the remote file or the local folder is missing, and
    /// [`SftpError::Failed`] when the remote path is not a regular file or is larger than 100 MiB.
    pub async fn download(&self, remote: &str, local_path: &str) -> Result<(), SftpError> {
        self.ensure_open()?;
        let remote = check_path(remote)?;
        let local = check_path(local_path)?;

        let metadata = self
            .session
            .metadata(remote)
            .await
            .map_err(map_client_error)?;
        check_remote_source(&metadata)?;

        let partial = partial_path(local);
        let outcome = match self.copy_remote_to(remote, &partial).await {
            Ok(()) => tokio::fs::rename(&partial, local)
                .await
                .map_err(map_local_io),
            Err(error) => Err(error),
        };
        if outcome.is_err() {
            // The partial file is not a usable copy, so it goes. Nothing reports the removal failing.
            let _ = tokio::fs::remove_file(&partial).await;
        }
        outcome
    }

    /// Uploads the local file `local_path` to the remote path `remote`, replacing the remote file if it exists.
    ///
    /// A file larger than 100 MiB is refused before the remote file is created. If the transfer fails after that,
    /// the remote file may hold a partial copy.
    ///
    /// # Errors
    ///
    /// Returns [`SftpError::NotFound`] when the local file or the remote folder is missing, and
    /// [`SftpError::Failed`] when the local path is not a regular file or is larger than 100 MiB.
    pub async fn upload(&self, local_path: &str, remote: &str) -> Result<(), SftpError> {
        self.ensure_open()?;
        let local = check_path(local_path)?;
        let remote = check_path(remote)?;

        let metadata = tokio::fs::metadata(local).await.map_err(map_local_io)?;
        if !metadata.is_file() {
            return Err(SftpError::Failed(MSG_NOT_A_FILE));
        }
        check_size(metadata.len())?;

        let mut source = LocalFile::open(local).await.map_err(map_local_io)?;
        let mut target = self
            .session
            .create(remote)
            .await
            .map_err(map_client_error)?;
        stream_with_limit(&mut source, &mut target, map_local_io, map_remote_io).await?;
        target.close().await.map_err(map_remote_io)
    }

    /// Creates the folder `path`. An existing file or folder at `path` is [`SftpError::PathExists`].
    ///
    /// # Errors
    ///
    /// Returns [`SftpError::PathExists`], [`SftpError::NotFound`] for a missing parent, or
    /// [`SftpError::PermissionDenied`].
    pub async fn mkdir(&self, path: &str) -> Result<(), SftpError> {
        self.ensure_open()?;
        let path = check_path(path)?;
        if self.exists(path).await? {
            return Err(SftpError::PathExists);
        }
        self.session
            .create_dir(path)
            .await
            .map_err(map_client_error)
    }

    /// Removes the file `path`, or the folder `path` when `is_dir` is true. A folder must be empty.
    ///
    /// # Errors
    ///
    /// Returns [`SftpError::NotFound`], [`SftpError::PermissionDenied`], or [`SftpError::Failed`] for a folder
    /// that is not empty.
    pub async fn remove(&self, path: &str, is_dir: bool) -> Result<(), SftpError> {
        self.ensure_open()?;
        let path = check_path(path)?;
        let outcome = if is_dir {
            self.session.remove_dir(path).await
        } else {
            self.session.remove_file(path).await
        };
        outcome.map_err(map_client_error)
    }

    /// Renames or moves `from` to `to`. An existing file or folder at `to` is [`SftpError::PathExists`]; this
    /// call never replaces it.
    ///
    /// # Errors
    ///
    /// Returns [`SftpError::NotFound`] when `from` does not exist, and [`SftpError::PathExists`] when `to`
    /// exists.
    pub async fn rename(&self, from: &str, to: &str) -> Result<(), SftpError> {
        self.ensure_open()?;
        let from = check_path(from)?;
        let to = check_path(to)?;
        if !self.exists(from).await? {
            return Err(SftpError::NotFound);
        }
        if self.exists(to).await? {
            return Err(SftpError::PathExists);
        }
        self.session
            .rename(from, to)
            .await
            .map_err(map_client_error)
    }

    /// Closes the SFTP session and its connection. Closing a closed session succeeds.
    ///
    /// # Errors
    ///
    /// Returns [`SftpError::Closed`] or [`SftpError::Failed`] when the close request cannot be sent.
    pub async fn close(&self) -> Result<(), SftpError> {
        if self.closed.swap(true, Ordering::AcqRel) {
            return Ok(());
        }
        self.session.close().await.map_err(map_client_error)
    }

    /// Reports whether a path exists. It uses `lstat`, so a dangling symbolic link counts as existing.
    async fn exists(&self, path: &str) -> Result<bool, SftpError> {
        match self.session.symlink_metadata(path).await {
            Ok(_) => Ok(true),
            Err(error) => match map_client_error(error) {
                SftpError::NotFound => Ok(false),
                other => Err(other),
            },
        }
    }

    /// Copies the remote file to `partial` in fixed-size pieces, then syncs the local file.
    async fn copy_remote_to(&self, remote: &str, partial: &Path) -> Result<(), SftpError> {
        let mut source = self.session.open(remote).await.map_err(map_client_error)?;
        let mut target = LocalFile::create(partial).await.map_err(map_local_io)?;
        stream_with_limit(&mut source, &mut target, map_remote_io, map_local_io).await?;
        target.sync_all().await.map_err(map_local_io)?;
        drop(target);
        source.close().await.map_err(map_remote_io)
    }

    fn ensure_open(&self) -> Result<(), SftpError> {
        if self.closed.load(Ordering::Acquire) {
            Err(SftpError::Closed)
        } else {
            Ok(())
        }
    }
}

/// Copies `source` to `sink` through one fixed buffer, and refuses a stream longer than the transfer limit. The
/// two mappers turn an I/O failure of each side into an error.
async fn stream_with_limit<R, W>(
    source: &mut R,
    sink: &mut W,
    map_source: fn(io::Error) -> SftpError,
    map_sink: fn(io::Error) -> SftpError,
) -> Result<(), SftpError>
where
    R: AsyncRead + Unpin,
    W: AsyncWrite + Unpin,
{
    let mut buffer = vec![0_u8; TRANSFER_BUFFER_BYTES];
    let mut copied: u64 = 0;
    loop {
        let read = source.read(&mut buffer).await.map_err(map_source)?;
        if read == 0 {
            break;
        }
        copied = copied.saturating_add(u64::try_from(read).unwrap_or(u64::MAX));
        check_size(copied)?;
        sink.write_all(&buffer[..read]).await.map_err(map_sink)?;
    }
    sink.flush().await.map_err(map_sink)
}

/// Refuses a size above the transfer limit. The message names no path.
fn check_size(bytes: u64) -> Result<(), SftpError> {
    if bytes > TRANSFER_LIMIT_BYTES {
        Err(SftpError::Failed(MSG_TOO_LARGE))
    } else {
        Ok(())
    }
}

/// A download reads only a regular file, and refuses one above the limit when the server reports its size.
fn check_remote_source(metadata: &Metadata) -> Result<(), SftpError> {
    if metadata.file_type() != FileType::File {
        return Err(SftpError::Failed(MSG_NOT_A_FILE));
    }
    match metadata.size {
        Some(size) => check_size(size),
        None => Ok(()),
    }
}

/// The local file that a download writes first: the target name with `.betterm-part` added.
fn partial_path(local: &str) -> PathBuf {
    let mut name = OsString::from(local);
    name.push(PARTIAL_SUFFIX);
    PathBuf::from(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_send_sync<T: Send + Sync>() {}

    #[test]
    fn the_client_can_move_between_threads() {
        assert_send_sync::<SftpClient>();
    }

    #[test]
    fn the_transfer_limit_is_64_mebibytes() {
        assert_eq!(TRANSFER_LIMIT_BYTES, 100 * 1024 * 1024);
        assert_eq!(check_size(TRANSFER_LIMIT_BYTES), Ok(()));
        assert_eq!(
            check_size(TRANSFER_LIMIT_BYTES + 1),
            Err(SftpError::Failed(MSG_TOO_LARGE))
        );
    }

    #[test]
    fn partial_file_name_adds_the_suffix_to_the_whole_name() {
        assert_eq!(
            partial_path("/home/user/report.pdf"),
            PathBuf::from("/home/user/report.pdf.betterm-part")
        );
        assert_eq!(partial_path("name"), PathBuf::from("name.betterm-part"));
    }
}
