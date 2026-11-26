use thiserror::Error;

/// Errors returned by betterm-ssh.
///
/// Messages never include host names, addresses, or key material. Callers
/// may log these errors.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum SshError {
    /// The operation has no implementation yet (milestone M1).
    #[error("operation not implemented")]
    NotImplemented,
    /// The server's host key is not trusted yet. The user must confirm it first.
    #[error("host key is not trusted")]
    HostKeyUnknown,
    /// The server's host key differs from the stored one. This is a hard block with an explicit reset flow.
    #[error("host key changed")]
    HostKeyChanged,
    /// The server rejected every offered authentication method.
    #[error("authentication failed")]
    AuthenticationFailed,
    /// The transport failed or the protocol was violated.
    #[error("transport error")]
    Transport,
}
