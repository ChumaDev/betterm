use core::fmt;

use betterm_ssh::SshError;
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

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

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
    fn the_message_names_the_code_and_never_the_detail() {
        let error = CoreError::new(ErrorCode::HostKeyUnknown, Some("SHA256:abc".to_owned()));
        assert_eq!(error.to_string(), "backend error: host-key-unknown");
    }
}
