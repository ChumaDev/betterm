use thiserror::Error;

/// Errors returned by betterm-crypto.
///
/// No variant carries key material, plaintext, a password, or a recovery code.
/// Decryption failures share one variant so that callers cannot tell a bad tag
/// from a bad key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum CryptoError {
    /// The KDF parameters are outside the floor and ceiling of ADR 0009.
    #[error("KDF parameters are outside the allowed range")]
    KdfParamsOutOfRange,
    /// The KDF salt is shorter than `MIN_KDF_SALT_LEN` (ADR 0009).
    #[error("KDF salt is shorter than the minimum length")]
    SaltTooShort,
    /// Key derivation failed.
    #[error("key derivation failed")]
    KeyDerivation,
    /// The operating system random source did not return bytes.
    #[error("random source unavailable")]
    RandomSource,
    /// Encryption failed.
    #[error("encryption failed")]
    Encryption,
    /// Authentication or decryption failed.
    #[error("decryption failed")]
    Decryption,
    /// The header MAC did not verify (ADR 0006, Header MAC checks).
    #[error("header MAC did not verify")]
    MacMismatch,
    /// A recovery code does not have 56 characters once hyphens and spaces are removed.
    #[error("recovery code has the wrong length")]
    RecoveryCodeLength,
    /// A recovery code has a character outside the Base32 alphabet A to Z and 2 to 7.
    #[error("recovery code has a character outside the alphabet")]
    RecoveryCodeCharacter,
    /// The checksum of a recovery code does not match its key.
    #[error("recovery code checksum does not match")]
    RecoveryCodeChecksum,
}
