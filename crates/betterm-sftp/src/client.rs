use betterm_ssh::SshConnection;

use crate::SftpError;

/// An SFTP session on top of an established SSH connection.
///
/// Placeholder. M1 holds the russh-sftp session here.
#[derive(Debug)]
pub struct SftpClient {
    _private: (),
}

impl SftpClient {
    /// Opens the SFTP subsystem on `connection`.
    ///
    /// # Errors
    ///
    /// Returns [`SftpError::NotImplemented`] until milestone M1.
    pub fn open(connection: &SshConnection) -> Result<Self, SftpError> {
        // M1: not implemented. Request the "sftp" subsystem and initialize russh-sftp.
        let _ = connection;
        Err(SftpError::NotImplemented)
    }
}
