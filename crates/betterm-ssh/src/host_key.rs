use russh::keys::{HashAlg, ssh_key};

use crate::SshError;

/// A host public key as the server presented it during the handshake.
///
/// The fingerprint is computed from the same bytes as the key, when the key is built. Public key bytes are not
/// secret, so `Debug` shows them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostKey {
    algorithm: String,
    public_key: Vec<u8>,
    fingerprint: String,
}

impl HostKey {
    /// Builds a host key from its SSH algorithm name (for example `ssh-ed25519`) and its wire-format public
    /// key blob.
    ///
    /// # Errors
    ///
    /// Returns [`SshError::Protocol`] if the blob is not a valid public key, or if its type differs from
    /// `algorithm`.
    pub fn from_wire(algorithm: &str, public_key: &[u8]) -> Result<Self, SshError> {
        let parsed = ssh_key::PublicKey::from_bytes(public_key).map_err(|_| SshError::Protocol)?;
        if parsed.algorithm().as_str() != algorithm {
            return Err(SshError::Protocol);
        }
        Ok(Self {
            algorithm: algorithm.to_owned(),
            public_key: public_key.to_vec(),
            fingerprint: parsed.fingerprint(HashAlg::Sha256).to_string(),
        })
    }

    /// Builds a host key from the key that russh gives the handler. The fingerprint comes from the same key.
    pub(crate) fn from_ssh_key(key: &ssh_key::PublicKey) -> Result<Self, SshError> {
        let blob = key.to_bytes().map_err(|_| SshError::Protocol)?;
        Ok(Self {
            algorithm: key.algorithm().as_str().to_owned(),
            public_key: blob,
            fingerprint: key.fingerprint(HashAlg::Sha256).to_string(),
        })
    }

    /// The SSH algorithm name, for example `ssh-ed25519`.
    #[must_use]
    pub fn algorithm(&self) -> &str {
        &self.algorithm
    }

    /// The wire-format public key blob. Store this with the algorithm name to remember the key.
    #[must_use]
    pub fn public_key(&self) -> &[u8] {
        &self.public_key
    }

    /// The SHA-256 fingerprint in the OpenSSH form: `SHA256:` and unpadded base64. This matches the output of
    /// `ssh-keygen -lf`.
    #[must_use]
    pub fn fingerprint(&self) -> &str {
        &self.fingerprint
    }
}

/// The result of checking a presented host key against trusted state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostKeyStatus {
    /// A stored key for this host and port equals the presented key. The connection may continue.
    Trusted,
    /// No key is stored for this host and port. `fingerprint` must be the fingerprint of the presented key.
    /// The user confirms it, and the caller then stores the key and connects with trust.
    Unknown {
        /// Fingerprint of the presented key.
        fingerprint: String,
    },
    /// A different key is stored for this host and port. The connection must not continue.
    Changed {
        /// Fingerprint of the stored key.
        expected_fingerprint: String,
    },
    /// The key is refused. The connection must not continue.
    Reject,
}

/// Looks up trusted host keys.
///
/// The app layer implements this trait on top of the vault's known-hosts store, so this crate has no vault
/// dependency. `verify` is a plain call made from inside the handshake, so it must return quickly and must not
/// wait on the network.
///
/// Implementations must return [`HostKeyStatus::Trusted`] only when a stored key for `host` and `port` equals
/// `presented`. A store that cannot be read returns [`HostKeyStatus::Reject`].
pub trait HostKeyVerifier: Send + Sync {
    /// Checks `presented` against the trusted state for `host` and `port`.
    fn verify(&self, host: &str, port: u16, presented: &HostKey) -> HostKeyStatus;
}

/// An ed25519 public key made for the unit tests of this crate. Its private half was discarded.
#[cfg(test)]
pub(crate) const UNIT_KEY_LINE: &str =
    "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIDhVMjZGhlXoIZTFmBbwObjbsoDW4Fm/UHTEkFppNQbZ";
/// The `ssh-keygen -lf` fingerprint of [`UNIT_KEY_LINE`].
#[cfg(test)]
pub(crate) const UNIT_KEY_FINGERPRINT: &str = "SHA256:ZGlejZD6SeMvTdjaSP+b/FNgHhN2V5vqBvKD7ECsldM";

#[cfg(test)]
mod tests {
    use super::*;

    fn unit_key_blob() -> Vec<u8> {
        ssh_key::PublicKey::from_openssh(UNIT_KEY_LINE)
            .and_then(|key| key.to_bytes())
            .expect("fixture key parses")
    }

    #[test]
    fn fingerprint_matches_ssh_keygen() {
        let key = HostKey::from_wire("ssh-ed25519", &unit_key_blob()).expect("valid key");
        assert_eq!(key.fingerprint(), UNIT_KEY_FINGERPRINT);
        assert_eq!(key.algorithm(), "ssh-ed25519");
        assert_eq!(key.public_key(), unit_key_blob().as_slice());
    }

    #[test]
    fn from_wire_rejects_a_mismatched_algorithm() {
        let result = HostKey::from_wire("ssh-rsa", &unit_key_blob());
        assert_eq!(result, Err(SshError::Protocol));
    }

    #[test]
    fn from_wire_rejects_garbage() {
        let result = HostKey::from_wire("ssh-ed25519", &[0, 0, 0, 3, 1, 2]);
        assert_eq!(result, Err(SshError::Protocol));
    }
}
