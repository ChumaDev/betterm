use thiserror::Error;

/// Errors returned by betterm-vault.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum VaultError {
    /// The operation has no implementation yet (milestone M1).
    #[error("operation not implemented")]
    NotImplemented,
    /// A record does not verify: a repeated field differs from the envelope, or a stored record with
    /// the same id has different bytes. Nothing was overwritten. The message carries no ids.
    #[error("record integrity check failed")]
    Integrity,
    /// A cryptographic operation failed.
    #[error(transparent)]
    Crypto(#[from] betterm_crypto::CryptoError),
}
