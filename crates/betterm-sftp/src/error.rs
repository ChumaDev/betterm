use thiserror::Error;

/// Errors returned by betterm-sftp.
#[derive(Debug, Error)]
pub enum SftpError {
    /// The operation has no implementation yet (milestone M1).
    #[error("operation not implemented")]
    NotImplemented,
    /// The underlying SSH connection failed.
    #[error(transparent)]
    Ssh(#[from] betterm_ssh::SshError),
}
