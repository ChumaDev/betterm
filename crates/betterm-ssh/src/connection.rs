use crate::{HostKeyVerifier, SshError};

/// An established and authenticated SSH connection.
///
/// Placeholder. M1 wraps the russh session handle here.
#[derive(Debug)]
pub struct SshConnection {
    _private: (),
}

impl SshConnection {
    /// Connects to `host` on `port` and authenticates.
    ///
    /// The host key is checked through `verifier` during the handshake, before
    /// any authentication attempt.
    ///
    /// # Errors
    ///
    /// Returns [`SshError::NotImplemented`] until milestone M1.
    pub fn connect(
        host: &str,
        port: u16,
        verifier: &dyn HostKeyVerifier,
    ) -> Result<Self, SshError> {
        // M1: not implemented. Connect with russh, verify the host key, then authenticate.
        let _ = (host, port, verifier);
        Err(SshError::NotImplemented)
    }
}
