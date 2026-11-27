use thiserror::Error;

/// Errors returned by betterm-ssh.
///
/// No variant carries a host name, an address, a secret, a user name, or session output. The only data a
/// variant carries is a host key fingerprint (`SHA256:` followed by unpadded base64, as `ssh-keygen -lf`
/// prints it). A fingerprint is public, so callers may show it to the user.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum SshError {
    /// The server's host key is not trusted yet. The user confirms `fingerprint`, and the caller connects
    /// again with trust.
    #[error("host key is not trusted")]
    HostKeyUnknown {
        /// Fingerprint of the key the server presented.
        fingerprint: String,
    },
    /// The server's host key differs from the stored one. This is a hard block. The slice has no override.
    #[error("host key changed")]
    HostKeyChanged {
        /// Fingerprint of the key the server presented.
        fingerprint: String,
    },
    /// The verifier refused the host key for a reason other than unknown or changed.
    #[error("host key rejected")]
    HostKeyRejected,
    /// The server rejected every offered authentication method, or the password or key was refused.
    #[error("authentication failed")]
    AuthFailed,
    /// The name lookup, the TCP connection, or the SSH handshake failed, or the connect timeout passed.
    #[error("host unreachable")]
    Unreachable,
    /// The session or connection is closed, so the operation cannot run.
    #[error("session closed")]
    Closed,
    /// The peer broke the SSH protocol, or refused a channel or terminal request.
    #[error("protocol error")]
    Protocol,
    /// The private key cannot be read, or its passphrase is wrong, or its type is not supported.
    #[error("private key could not be read")]
    InvalidKey,
    /// An argument is out of range, for example a terminal size of zero.
    #[error("invalid input")]
    InvalidInput,
}
