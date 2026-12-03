//! The login material of a host: its kind, and the secret it carries as the UI sends it.

use core::fmt;

use betterm_secret::{SecretBytes, SecretString};
use serde::Serialize;

/// How a host logs in. It serializes as `"password"` or `"key"`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum AuthKind {
    /// A login password.
    Password,
    /// A private key, with an optional passphrase.
    Key,
}

/// The secret login material of a host, as the UI sends it.
///
/// It derives neither `Clone` nor `PartialEq`, and it has no `Serialize`. Its `Debug` names the kind only.
/// Deserialization reads the secret fields straight into secret types.
pub enum HostAuth {
    /// A login password.
    Password(SecretString),
    /// A private key in PEM text, with the passphrase when the key is encrypted. It is stored as its own record.
    Key {
        /// The PEM text of the key.
        key_pem: SecretBytes,
        /// The passphrase, or `None` for an unencrypted key.
        passphrase: Option<SecretString>,
    },
}

impl HostAuth {
    /// The kind of login, without the secret.
    #[must_use]
    pub fn kind(&self) -> AuthKind {
        match self {
            Self::Password(_) => AuthKind::Password,
            Self::Key { .. } => AuthKind::Key,
        }
    }
}

impl fmt::Debug for HostAuth {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Password(_) => f.write_str("HostAuth::Password"),
            Self::Key { .. } => f.write_str("HostAuth::Key"),
        }
    }
}
