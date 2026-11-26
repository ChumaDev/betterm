use thiserror::Error;

/// Errors returned to the UI layer.
#[derive(Debug, Error)]
pub enum CoreError {
    /// The operation has no implementation yet.
    #[error("operation not implemented")]
    NotImplemented,
    /// The vault must be unlocked before this operation.
    #[error("vault is locked")]
    VaultLocked,
    /// A vault operation failed.
    #[error(transparent)]
    Vault(#[from] betterm_vault::VaultError),
    /// An SSH operation failed.
    #[error(transparent)]
    Ssh(#[from] betterm_ssh::SshError),
    /// An SFTP operation failed.
    #[error(transparent)]
    Sftp(#[from] betterm_sftp::SftpError),
}
