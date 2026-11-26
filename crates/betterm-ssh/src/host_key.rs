use crate::SshError;

/// A host public key as the server presented it during the handshake.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostKey {
    /// Algorithm name, for example "ssh-ed25519".
    pub algorithm: String,
    /// Raw public key blob.
    pub public_key: Vec<u8>,
}

/// Outcome of checking a presented host key against trusted state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostKeyStatus {
    /// A stored key for this host and port matches the presented key.
    Trusted,
    /// No key is stored for this host and port. The user confirms it, and it is then stored.
    Unknown,
    /// A different key is stored for this host and port. The connection must not continue.
    Changed,
}

/// Looks up trusted host keys.
///
/// The UI layer implements this trait on top of the vault's known-hosts store.
/// Implementations must not return [`HostKeyStatus::Trusted`] without a
/// matching stored key.
pub trait HostKeyVerifier {
    /// Checks `presented` against the trusted state for `host` and `port`.
    ///
    /// # Errors
    ///
    /// Returns an error if the trusted state cannot be read.
    fn verify(&self, host: &str, port: u16, presented: &HostKey)
    -> Result<HostKeyStatus, SshError>;
}
