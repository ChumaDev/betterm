use core::fmt;

use betterm_crypto::CryptoError;
use betterm_sftp::SftpError;
use betterm_ssh::SshError;
use betterm_vault::VaultError;
use serde::Serialize;
use thiserror::Error;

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
    /// The password does not open the vault. The detail is always absent.
    WrongPassword,
    /// The recovery code is malformed, or it does not open the vault. The detail is always absent.
    RecoveryInvalid,
    /// The vault file fails its integrity check, or its layout is malformed. The detail is always absent.
    VaultIntegrity,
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
            Self::WrongPassword => "wrong-password",
            Self::RecoveryInvalid => "recovery-invalid",
            Self::VaultIntegrity => "vault-integrity",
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

/// Maps every betterm-vault error to a contract code. The vault codes carry no detail.
///
/// `NotFound` maps to `not-found`, which is right for an item. Opening or restoring a vault maps a missing file to
/// `vault-absent` before this mapping runs. A failed random source is `vault-io`, and every other crypto failure is
/// `vault-integrity`, because the file or its keys did not check out.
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

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn every_sftp_error_maps_to_its_contract_code_with_no_detail() {
        let cases = [
            (SftpError::NotFound, "not-found"),
            (SftpError::PathExists, "path-exists"),
            (SftpError::PermissionDenied, "permission-denied"),
            (SftpError::Closed, "sftp-closed"),
            (SftpError::InvalidPath, "invalid-path"),
            (SftpError::Failed("a fixed phrase"), "sftp-failed"),
        ];
        for (error, code) in cases {
            let mapped = CoreError::from(error);
            assert_eq!(mapped.code().as_str(), code);
            assert_eq!(mapped.detail(), None);
        }
    }

    #[test]
    fn an_ssh_error_from_an_sftp_open_keeps_its_host_key_mapping() {
        let unknown = CoreError::from(SftpError::Ssh(SshError::HostKeyUnknown {
            fingerprint: "SHA256:abc".to_owned(),
        }));
        assert_eq!(unknown.code(), ErrorCode::HostKeyUnknown);
        assert_eq!(unknown.detail(), Some("SHA256:abc"));
        let refused = CoreError::from(SftpError::Ssh(SshError::AuthFailed));
        assert_eq!(refused.code(), ErrorCode::AuthFailed);
        assert_eq!(refused.detail(), None);
    }

    #[test]
    fn every_ssh_error_maps_to_its_contract_code() {
        let cases = [
            (
                SshError::HostKeyUnknown {
                    fingerprint: "SHA256:x".to_owned(),
                },
                ErrorCode::HostKeyUnknown,
            ),
            (
                SshError::HostKeyChanged {
                    fingerprint: "SHA256:x".to_owned(),
                },
                ErrorCode::HostKeyChanged,
            ),
            (SshError::HostKeyRejected, ErrorCode::HostKeyRejected),
            (SshError::AuthFailed, ErrorCode::AuthFailed),
            (SshError::Unreachable, ErrorCode::Unreachable),
            (SshError::Protocol, ErrorCode::Unreachable),
            (SshError::Closed, ErrorCode::SessionClosed),
            (SshError::InvalidKey, ErrorCode::InvalidInput),
            (SshError::InvalidInput, ErrorCode::InvalidInput),
        ];
        for (error, code) in cases {
            assert_eq!(CoreError::from(error).code(), code);
        }
    }

    #[test]
    fn host_key_unknown_and_changed_carry_the_presented_fingerprint() {
        let unknown = CoreError::from(SshError::HostKeyUnknown {
            fingerprint: "SHA256:abc".to_owned(),
        });
        assert_eq!(unknown.detail(), Some("SHA256:abc"));
        let changed = CoreError::from(SshError::HostKeyChanged {
            fingerprint: "SHA256:abc".to_owned(),
        });
        assert_eq!(changed.code(), ErrorCode::HostKeyChanged);
        assert_eq!(changed.detail(), Some("SHA256:abc"));
    }

    #[test]
    fn host_key_rejected_maps_to_its_own_code_with_no_detail() {
        let rejected = CoreError::from(SshError::HostKeyRejected);
        assert_eq!(rejected.code(), ErrorCode::HostKeyRejected);
        assert_eq!(rejected.code().as_str(), "host-key-rejected");
        assert_ne!(rejected.code(), ErrorCode::HostKeyChanged);
        assert_eq!(rejected.detail(), None);
        assert_eq!(
            serde_json::to_value(&rejected).expect("serializes"),
            json!({ "code": "host-key-rejected", "detail": null })
        );
    }

    #[test]
    fn errors_without_a_fingerprint_carry_no_detail() {
        assert_eq!(CoreError::from(SshError::AuthFailed).detail(), None);
        assert_eq!(CoreError::from(SshError::Unreachable).detail(), None);
        assert_eq!(CoreError::from(SshError::Protocol).detail(), None);
        assert_eq!(CoreError::from(SshError::HostKeyRejected).detail(), None);
    }

    #[test]
    fn the_serialized_shape_is_code_and_detail() {
        let unknown = CoreError::new(ErrorCode::HostKeyUnknown, Some("SHA256:abc".to_owned()));
        assert_eq!(
            serde_json::to_value(&unknown).expect("serializes"),
            json!({ "code": "host-key-unknown", "detail": "SHA256:abc" })
        );
        let plain = CoreError::of(ErrorCode::NotFound);
        assert_eq!(
            serde_json::to_value(&plain).expect("serializes"),
            json!({ "code": "not-found", "detail": null })
        );
    }

    #[test]
    fn every_code_serializes_as_its_contract_string() {
        let codes = [
            ErrorCode::HostKeyUnknown,
            ErrorCode::HostKeyChanged,
            ErrorCode::HostKeyRejected,
            ErrorCode::AuthFailed,
            ErrorCode::Unreachable,
            ErrorCode::SessionClosed,
            ErrorCode::NotFound,
            ErrorCode::InvalidInput,
            ErrorCode::NotImplemented,
            ErrorCode::SftpFailed,
            ErrorCode::PathExists,
            ErrorCode::PermissionDenied,
            ErrorCode::SftpClosed,
            ErrorCode::InvalidPath,
            ErrorCode::VaultLocked,
            ErrorCode::VaultAbsent,
            ErrorCode::VaultExists,
            ErrorCode::WrongPassword,
            ErrorCode::RecoveryInvalid,
            ErrorCode::VaultIntegrity,
            ErrorCode::VaultIo,
        ];
        for code in codes {
            assert_eq!(
                serde_json::to_value(code).expect("serializes"),
                json!(code.as_str())
            );
        }
        // The contract strings are unique, so no two codes share one.
        let strings: std::collections::BTreeSet<&str> =
            codes.iter().map(|code| code.as_str()).collect();
        assert_eq!(strings.len(), codes.len());
    }

    #[test]
    fn every_vault_error_maps_to_its_code_with_no_detail() {
        let cases = [
            (VaultError::NotImplemented, "not-implemented"),
            (VaultError::WrongPassword, "wrong-password"),
            (VaultError::RecoveryInvalid, "recovery-invalid"),
            (VaultError::NotFound, "not-found"),
            (VaultError::InUse, "invalid-input"),
            (VaultError::AlreadyExists, "vault-exists"),
            (VaultError::Io(std::io::ErrorKind::Other), "vault-io"),
            (VaultError::Format, "vault-integrity"),
            (VaultError::Integrity, "vault-integrity"),
            (VaultError::Crypto(CryptoError::RandomSource), "vault-io"),
            (
                VaultError::Crypto(CryptoError::MacMismatch),
                "vault-integrity",
            ),
        ];
        for (error, code) in cases {
            let mapped = CoreError::from(error);
            assert_eq!(mapped.code().as_str(), code);
            assert_eq!(mapped.detail(), None);
        }
    }

    #[test]
    fn the_message_names_the_code_and_never_the_detail() {
        let error = CoreError::new(ErrorCode::HostKeyUnknown, Some("SHA256:abc".to_owned()));
        assert_eq!(error.to_string(), "backend error: host-key-unknown");
    }
}
