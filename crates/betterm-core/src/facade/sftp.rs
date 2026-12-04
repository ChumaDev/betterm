//! The SFTP commands of the facade: open, list, transfer, change and close a session.

use betterm_sftp::{SftpClient, SftpError};
use betterm_ssh::SshError;

use crate::error::{CoreError, ErrorCode};
use crate::sftp::SftpEntryView;

use super::Betterm;

impl Betterm {
    /// Opens an SFTP session to a host. It makes its own SSH connection with the host's stored credentials and the
    /// same known-host rules as [`Betterm::connect`]. It returns the SFTP session id.
    ///
    /// `trust_host_key` works as it does for connect. A `host-key-unknown` failure carries the fingerprint, and a
    /// retry with `trust_host_key` true trusts only that fingerprint.
    ///
    /// # Errors
    ///
    /// Returns `vault-locked` or `vault-absent` when the vault is not open, `not-found` for an unknown host or a staged
    /// Quick connect target, and `vault-locked` when a lock cancels the open. The host key and authentication codes are
    /// those of connect. A failure of the SSH connection maps as it does for connect. A
    /// failed SFTP handshake is `sftp-failed` or `sftp-closed`.
    pub async fn sftp_open(
        &self,
        host_id: &str,
        trust_host_key: bool,
    ) -> Result<String, CoreError> {
        // A staged Quick connect target has no SFTP session. The UI offers none, and a target is not a saved host.
        self.refuse_staged(host_id)?;
        let (host, options, _) = self.login(host_id, None)?;
        // A lock cancels this handshake too, so the password is not sent after it.
        let mut attempt = self.attempts.begin(host, false);
        self.may_go_on(host, false).map_err(CoreError::of)?;
        let verifier = self.verifier_for(host, false, trust_host_key);
        match attempt.run(SftpClient::connect(options, verifier)).await {
            Err(code) => Err(CoreError::of(code)),
            Ok(Ok(client)) => match self.sftp.insert_while(client, || self.vault_is_open()) {
                Ok(id) => Ok(id),
                Err(client) => {
                    // The vault locked while the client connected. The client is closed, not stored.
                    tokio::spawn(async move {
                        let _ = client.close().await;
                    });
                    Err(CoreError::of(ErrorCode::VaultLocked))
                }
            },
            Ok(Err(error)) => {
                if let SftpError::Ssh(SshError::HostKeyUnknown { fingerprint }) = &error {
                    self.remember_fingerprint(host, false, fingerprint);
                }
                Err(CoreError::from(error))
            }
        }
    }

    /// The login folder of an SFTP session, as the server resolves it.
    ///
    /// # Errors
    ///
    /// Returns `sftp-closed` for a closed or unknown session, and `sftp-failed` when the server cannot resolve it.
    pub async fn sftp_home(&self, sftp_id: &str) -> Result<String, CoreError> {
        self.sftp.home(sftp_id).await
    }

    /// Lists the entries of a remote folder, sorted by name. The `.` and `..` entries are not listed.
    ///
    /// # Errors
    ///
    /// Returns `sftp-closed` for a closed or unknown session, `invalid-path` for an empty path, `not-found` when the
    /// folder is missing, and `permission-denied` when it cannot be read.
    pub async fn sftp_list(
        &self,
        sftp_id: &str,
        path: &str,
    ) -> Result<Vec<SftpEntryView>, CoreError> {
        self.sftp.list(sftp_id, path).await
    }

    /// Downloads a remote file to a local path. The file arrives whole or not at all.
    ///
    /// # Errors
    ///
    /// Returns `sftp-closed` for a closed or unknown session, `invalid-path` for an empty path, `not-found` for a
    /// missing file, `permission-denied`, and `sftp-failed` for a transfer that does not complete or a file over
    /// 100 MiB.
    pub async fn sftp_download(
        &self,
        sftp_id: &str,
        remote_path: &str,
        local_path: &str,
    ) -> Result<(), CoreError> {
        self.sftp.download(sftp_id, remote_path, local_path).await
    }

    /// Uploads a local file to a remote path, replacing the remote file if it exists.
    ///
    /// # Errors
    ///
    /// Returns `sftp-closed` for a closed or unknown session, `invalid-path` for an empty path, `not-found` for a
    /// missing local file or remote folder, `permission-denied`, and `sftp-failed` for a file over 100 MiB or a
    /// transfer that does not complete.
    pub async fn sftp_upload(
        &self,
        sftp_id: &str,
        local_path: &str,
        remote_path: &str,
    ) -> Result<(), CoreError> {
        self.sftp.upload(sftp_id, local_path, remote_path).await
    }

    /// Creates a remote folder.
    ///
    /// # Errors
    ///
    /// Returns `sftp-closed` for a closed or unknown session, `path-exists` when the path is taken, `not-found` for a
    /// missing parent, and `permission-denied`.
    pub async fn sftp_mkdir(&self, sftp_id: &str, path: &str) -> Result<(), CoreError> {
        self.sftp.mkdir(sftp_id, path).await
    }

    /// Removes a remote file, or a remote folder when `is_dir` is true. A folder must be empty.
    ///
    /// # Errors
    ///
    /// Returns `sftp-closed` for a closed or unknown session, `not-found` for a missing path, `permission-denied`,
    /// and `sftp-failed` for a folder that is not empty.
    pub async fn sftp_remove(
        &self,
        sftp_id: &str,
        path: &str,
        is_dir: bool,
    ) -> Result<(), CoreError> {
        self.sftp.remove(sftp_id, path, is_dir).await
    }

    /// Renames or moves a remote path. An existing path at the target is never replaced.
    ///
    /// # Errors
    ///
    /// Returns `sftp-closed` for a closed or unknown session, `not-found` when the source is missing, `path-exists`
    /// when the target exists, and `permission-denied`.
    pub async fn sftp_rename(
        &self,
        sftp_id: &str,
        from_path: &str,
        to_path: &str,
    ) -> Result<(), CoreError> {
        self.sftp.rename(sftp_id, from_path, to_path).await
    }

    /// Closes an SFTP session and its connection. The id is `sftp-closed` from then on.
    ///
    /// # Errors
    ///
    /// Returns `sftp-closed` for a closed or unknown session.
    pub async fn sftp_close(&self, sftp_id: &str) -> Result<(), CoreError> {
        self.sftp.close(sftp_id).await
    }
}
