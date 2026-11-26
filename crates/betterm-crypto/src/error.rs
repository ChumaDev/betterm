use thiserror::Error;

/// Errors returned by betterm-crypto.
///
/// No variant carries key material, plaintext, or a password. Decryption
/// failures share one variant so that callers cannot tell a bad tag from a
/// bad key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum CryptoError {
    /// The operation has no implementation yet (milestone M1).
    #[error("operation not implemented")]
    NotImplemented,
    /// The KDF parameters are outside the floor and ceiling of ADR 0009.
    #[error("KDF parameters are outside the allowed range")]
    KdfParamsOutOfRange,
    /// Key derivation failed.
    #[error("key derivation failed")]
    KeyDerivation,
    /// Encryption failed.
    #[error("encryption failed")]
    Encryption,
    /// Authentication or decryption failed.
    #[error("decryption failed")]
    Decryption,
}
