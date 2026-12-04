//! Maps the errors of the lower crates to the contract codes. Each mapping is fixed, so the UI sees the same code
//! for the same failure.

use betterm_crypto::CryptoError;
use betterm_sftp::SftpError;
use betterm_ssh::SshError;
use betterm_vault::VaultError;

use super::{CoreError, ErrorCode};

/// Maps every betterm-vault error to a contract code. The vault codes carry no detail.
///
/// `NotFound` maps to `not-found`, which is right for an item. Opening or restoring a vault maps a missing file to
/// `vault-absent` before this mapping runs. A failed random source is `vault-io`, and every other crypto failure is
/// `vault-integrity`, because the file or its keys did not check out. A fork is `vault-fork`, not an integrity
/// failure: the file is sound, and the user chooses a body. A choice made from heads that have changed is
/// `fork-changed`. A choice for an item with no fork, or for a head the user was not shown, is `invalid-input`.
impl From<VaultError> for CoreError {
    fn from(error: VaultError) -> Self {
        let code = match error {
            VaultError::NotImplemented => ErrorCode::NotImplemented,
            VaultError::WrongPassword => ErrorCode::WrongPassword,
            VaultError::RecoveryInvalid => ErrorCode::RecoveryInvalid,
            VaultError::NotFound => ErrorCode::NotFound,
            // The core removes a key only when no host refers to it, and it ignores this refusal. No command returns
            // it, so the code is a fixed fallback.
            VaultError::InUse => ErrorCode::InvalidInput,
            VaultError::AlreadyExists => ErrorCode::VaultExists,
            VaultError::Busy => ErrorCode::VaultBusy,
            VaultError::Fork => ErrorCode::VaultFork,
            VaultError::ForkChanged => ErrorCode::ForkChanged,
            VaultError::NotForked | VaultError::HeadNotSeen => ErrorCode::InvalidInput,
            VaultError::Io(_) | VaultError::Crypto(CryptoError::RandomSource) => ErrorCode::VaultIo,
            VaultError::Format | VaultError::Integrity | VaultError::Crypto(_) => {
                ErrorCode::VaultIntegrity
            }
        };
        Self::of(code)
    }
}

/// Maps every betterm-ssh error to a contract code. The mapping is fixed, so the UI sees the same code for the
/// same failure.
///
/// The host key errors keep the fingerprint of the presented key as their detail, except
/// [`SshError::HostKeyRejected`], which has no fingerprint and maps to `host-key-rejected` with no detail.
///
/// Two betterm-ssh errors have no contract code of their own, so they map to the nearest one:
/// [`SshError::Protocol`] to `unreachable` (the peer did not complete the session), and [`SshError::InvalidKey`] to
/// `invalid-input`.
impl From<SshError> for CoreError {
    fn from(error: SshError) -> Self {
        match error {
            SshError::HostKeyUnknown { fingerprint } => {
                Self::new(ErrorCode::HostKeyUnknown, Some(fingerprint))
            }
            SshError::HostKeyChanged { fingerprint } => {
                Self::new(ErrorCode::HostKeyChanged, Some(fingerprint))
            }
            SshError::HostKeyRejected => Self::of(ErrorCode::HostKeyRejected),
            SshError::AuthFailed => Self::of(ErrorCode::AuthFailed),
            SshError::Unreachable | SshError::Protocol => Self::of(ErrorCode::Unreachable),
            SshError::Closed => Self::of(ErrorCode::SessionClosed),
            SshError::InvalidKey | SshError::InvalidInput => Self::of(ErrorCode::InvalidInput),
        }
    }
}

/// Maps every betterm-sftp error to a contract code. The SFTP codes carry no detail. An SSH error that comes out of
/// opening the SFTP connection keeps the mapping of [`SshError`], so a host key prompt still gets its fingerprint.
impl From<SftpError> for CoreError {
    fn from(error: SftpError) -> Self {
        match error {
            // A missing file or folder is reported with the code the contract already has for a missing target.
            SftpError::NotFound => Self::of(ErrorCode::NotFound),
            SftpError::PathExists => Self::of(ErrorCode::PathExists),
            SftpError::PermissionDenied => Self::of(ErrorCode::PermissionDenied),
            SftpError::Closed => Self::of(ErrorCode::SftpClosed),
            SftpError::InvalidPath => Self::of(ErrorCode::InvalidPath),
            SftpError::Failed(_) => Self::of(ErrorCode::SftpFailed),
            SftpError::Ssh(error) => Self::from(error),
        }
    }
}
