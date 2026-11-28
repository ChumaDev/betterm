//! The client side of the handshake: the host key check, and the reason a refused key is reported. The rules are in
//! docs/ARCHITECTURE.md section 5.2 and docs/THREAT_MODEL.md I10 to I12.

use std::sync::{Arc, Mutex};

use russh::Error as RusshError;
use russh::client::Handler;

use crate::{HostKey, HostKeyStatus, HostKeyVerifier, SshError};

#[cfg(test)]
mod tests;

/// The reason a host key was refused during the handshake.
///
/// russh reports a refused key only as a generic error, so the handler stores the reason here and `connect`
/// reads it back.
pub(super) type Refusal = Arc<Mutex<Option<SshError>>>;

/// The client side of the handshake. russh calls `check_server_key` with the presented host key.
pub(crate) struct ClientHandler {
    host: String,
    port: u16,
    verifier: Arc<dyn HostKeyVerifier>,
    refusal: Refusal,
}

impl ClientHandler {
    /// A handler for the host `host` on `port`. The verifier decides on the presented key, and a refusal is stored
    /// in `refusal`.
    pub(super) fn new(
        host: String,
        port: u16,
        verifier: Arc<dyn HostKeyVerifier>,
        refusal: Refusal,
    ) -> Self {
        Self {
            host,
            port,
            verifier,
            refusal,
        }
    }

    fn refuse(&self, error: SshError) {
        if let Ok(mut slot) = self.refusal.lock() {
            *slot = Some(error);
        }
    }
}

impl Handler for ClientHandler {
    type Error = RusshError;

    async fn check_server_key(
        &mut self,
        server_public_key: &russh::keys::PublicKeyOrCertificate,
    ) -> Result<bool, Self::Error> {
        // Host certificates are not supported: only a plain public key can be checked against known hosts.
        let russh::keys::PublicKeyOrCertificate::PublicKey { key, .. } = server_public_key else {
            self.refuse(SshError::InvalidKey);
            return Ok(false);
        };
        let presented = match HostKey::from_ssh_key(key) {
            Ok(key) => key,
            Err(error) => {
                self.refuse(error);
                return Ok(false);
            }
        };
        let presented_fingerprint = presented.fingerprint().to_owned();
        let refusal = match self.verifier.verify(&self.host, self.port, &presented) {
            HostKeyStatus::Trusted => return Ok(true),
            // The verifier must name the presented key. A different fingerprint would show the user a key the
            // server did not send, so it is refused as a rejection.
            HostKeyStatus::Unknown { fingerprint } if fingerprint == presented_fingerprint => {
                SshError::HostKeyUnknown { fingerprint }
            }
            HostKeyStatus::Changed { .. } => SshError::HostKeyChanged {
                fingerprint: presented_fingerprint,
            },
            HostKeyStatus::Unknown { .. } | HostKeyStatus::Reject => SshError::HostKeyRejected,
        };
        self.refuse(refusal);
        Ok(false)
    }
}

/// Maps a failure from `client::connect`. A key refusal that the handler recorded takes precedence, because
/// russh reports every refused key as the same generic error.
pub(super) fn map_connect_error(refusal: &Refusal, error: RusshError) -> SshError {
    let recorded = refusal.lock().ok().and_then(|slot| (*slot).clone());
    if let Some(recorded) = recorded {
        return recorded;
    }
    match error {
        RusshError::IO(_)
        | RusshError::HUP
        | RusshError::ConnectionTimeout
        | RusshError::KeepaliveTimeout => SshError::Unreachable,
        _ => SshError::Protocol,
    }
}
