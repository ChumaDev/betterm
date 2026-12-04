//! The contract codes and the error that carries them. The mappings from the lower crates' errors are in
//! `error/map.rs`, and their tests are in `error/tests.rs`.

use core::fmt;

use serde::Serialize;
use thiserror::Error;

mod map;

#[cfg(test)]
mod tests;

/// The codes of the IPC contract, as they appear in the `code` field of a [`CoreError`].
///
/// A code never carries a secret, a host name, or session output.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ErrorCode {
    /// The server's host key is not trusted yet. The detail is its fingerprint.
    HostKeyUnknown,
    /// The server's host key differs from the stored key. This is a hard block. The detail is the fingerprint of
    /// the key the server presented.
    HostKeyChanged,
    /// The verifier refused the host key for a reason other than unknown or changed, for example because its store
    /// could not be read. This is a hard block with no override. It carries no detail.
    HostKeyRejected,
    /// The server refused the credentials.
    AuthFailed,
    /// The host could not be reached, or the SSH handshake did not complete.
    Unreachable,
    /// The session or connection is closed, so the operation cannot run.
    SessionClosed,
    /// The host or session named by the id does not exist.
    NotFound,
    /// An argument is invalid.
    InvalidInput,
    /// The operation has no implementation yet.
    NotImplemented,
    /// An SFTP operation failed for a reason that has no code of its own. The detail is always absent.
    SftpFailed,
    /// An SFTP operation would replace an existing file or folder, so it did not run. The detail is always absent.
    PathExists,
    /// The server or this system refused the operation. The detail is always absent.
    PermissionDenied,
    /// The SFTP session is closed or unknown, so the operation cannot run. The detail is always absent.
    SftpClosed,
    /// An SFTP path is empty or holds a NUL byte. The detail is always absent.
    InvalidPath,
    /// The vault exists but is locked, so the hosts and known hosts cannot be read or written. The detail is always
    /// absent.
    VaultLocked,
    /// No vault file is at the configured path, or no path is configured. The detail is always absent.
    VaultAbsent,
    /// A vault already exists at the path, so nothing was created. The detail is always absent.
    VaultExists,
    /// Another open handle holds the vault file, so this one was not opened and nothing was written. The detail is
    /// always absent.
    VaultBusy,
    /// The password does not open the vault. The detail is always absent.
    WrongPassword,
    /// The recovery code is malformed, or it does not open the vault. The detail is always absent.
    RecoveryInvalid,
    /// The vault file fails its integrity check, or its layout is malformed. The detail is always absent.
    VaultIntegrity,
    /// The item has two versions whose bodies differ. Nothing was changed, and the user has to choose one. The
    /// detail is always absent.
    VaultFork,
    /// The fork's versions changed after the user was shown them, so the choice was not written. Nothing was changed,
    /// and the UI shows the versions again. The detail is always absent.
    ForkChanged,
    /// The vault file could not be read or written, or the operating system random source failed. The detail is
    /// always absent.
    VaultIo,
}

impl ErrorCode {
    /// The contract string for this code, for example `host-key-unknown`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::HostKeyUnknown => "host-key-unknown",
            Self::HostKeyChanged => "host-key-changed",
            Self::HostKeyRejected => "host-key-rejected",
            Self::AuthFailed => "auth-failed",
            Self::Unreachable => "unreachable",
            Self::SessionClosed => "session-closed",
            Self::NotFound => "not-found",
            Self::InvalidInput => "invalid-input",
            Self::NotImplemented => "not-implemented",
            Self::SftpFailed => "sftp-failed",
            Self::PathExists => "path-exists",
            Self::PermissionDenied => "permission-denied",
            Self::SftpClosed => "sftp-closed",
            Self::InvalidPath => "invalid-path",
            Self::VaultLocked => "vault-locked",
            Self::VaultAbsent => "vault-absent",
            Self::VaultExists => "vault-exists",
            Self::VaultBusy => "vault-busy",
            Self::WrongPassword => "wrong-password",
            Self::RecoveryInvalid => "recovery-invalid",
            Self::VaultIntegrity => "vault-integrity",
            Self::VaultFork => "vault-fork",
            Self::ForkChanged => "fork-changed",
            Self::VaultIo => "vault-io",
        }
    }
}

impl fmt::Display for ErrorCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// An error returned to the UI layer. It serializes as `{ "code": string, "detail": string | null }`.
///
/// `detail` is the fingerprint for `host-key-unknown` and `host-key-changed`, and `None` otherwise. It never holds a
/// secret or a host name, so the message and the detail are safe to show.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Error)]
#[error("backend error: {}", .code.as_str())]
pub struct CoreError {
    code: ErrorCode,
    detail: Option<String>,
}

impl CoreError {
    /// An error with `code` and an optional detail.
    pub(crate) fn new(code: ErrorCode, detail: Option<String>) -> Self {
        Self { code, detail }
    }

    /// An error with `code` and no detail.
    pub(crate) fn of(code: ErrorCode) -> Self {
        Self { code, detail: None }
    }

    /// The contract code.
    #[must_use]
    pub const fn code(&self) -> ErrorCode {
        self.code
    }

    /// The detail, if the code has one. For `host-key-unknown` and `host-key-changed` this is the fingerprint.
    #[must_use]
    pub fn detail(&self) -> Option<&str> {
        self.detail.as_deref()
    }
}
