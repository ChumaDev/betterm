use std::io;

use thiserror::Error;

/// Errors returned by betterm-vault.
///
/// No variant carries a path, a host name, a password, a recovery code, or key bytes. `Io` keeps only
/// the kind of the failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum VaultError {
    /// The operation has no implementation yet (a later milestone, or an item type outside this pass).
    #[error("operation not implemented")]
    NotImplemented,
    /// The password does not open this vault.
    #[error("the password does not open this vault")]
    WrongPassword,
    /// The recovery code is malformed, or it does not open this vault.
    #[error("the recovery code does not open this vault")]
    RecoveryInvalid,
    /// No live item with the given id exists.
    #[error("item not found")]
    NotFound,
    /// The item is still referenced by a live host, so it was not removed. Nothing was written.
    #[error("the item is still in use")]
    InUse,
    /// The item has heads with different bodies. Reads and writes of it fail until the user picks a body
    /// (ADR 0007, Forks and resolution). The file is kept as it is.
    #[error("the item has a fork that needs a choice")]
    Fork,
    /// The item has one head, so there is no fork to choose from. Nothing was written.
    #[error("the item has no fork")]
    NotForked,
    /// The heads of the fork are not the heads the caller was shown: a head was added or the fork was closed since.
    /// Nothing was written, and the caller shows the heads again (ADR 0007, Forks and resolution).
    #[error("the fork changed since it was shown")]
    ForkChanged,
    /// The chosen head is not one of the heads the caller was shown. Nothing was written.
    #[error("the chosen head was not one of the shown heads")]
    HeadNotSeen,
    /// A vault already exists at the path. Nothing was written.
    #[error("a vault already exists at this path")]
    AlreadyExists,
    /// Another open handle holds this vault file, so this one was not opened and nothing was written. Two handles
    /// would overwrite each other's records, so the second is refused (see `file::lock`).
    #[error("the vault is open in another handle")]
    Busy,
    /// The file could not be read or written.
    #[error("file operation failed: {0}")]
    Io(io::ErrorKind),
    /// The file is not a vault of this format version, or its layout is malformed.
    #[error("the vault file is malformed or unsupported")]
    Format,
    /// A header MAC or a record does not verify. Nothing from it is used. The message carries no ids.
    #[error("vault integrity check failed")]
    Integrity,
    /// A cryptographic operation failed.
    #[error(transparent)]
    Crypto(#[from] betterm_crypto::CryptoError),
}
