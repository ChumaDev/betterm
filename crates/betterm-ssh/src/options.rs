use core::fmt;
use std::time::Duration;

use betterm_secret::{SecretBytes, SecretString};

/// The default limit for the whole connect: the TCP connection, the handshake, and authentication.
pub const DEFAULT_CONNECT_TIMEOUT: Duration = Duration::from_secs(15);

/// The credentials for one login.
///
/// The secret values are dropped as soon as authentication ends. `Debug` names the kind only.
pub enum Credentials {
    /// A login password.
    Password(SecretString),
    /// A private key in PEM text (OpenSSH or PKCS#8), with an optional passphrase. The key bytes are secret
    /// material (ADR 0009), so they are held as [`SecretBytes`].
    PrivateKey {
        /// The PEM text of the key.
        pem: SecretBytes,
        /// The passphrase of an encrypted key, or `None`.
        passphrase: Option<SecretString>,
    },
}

impl fmt::Debug for Credentials {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Password(_) => f.write_str("Credentials::Password"),
            Self::PrivateKey { .. } => f.write_str("Credentials::PrivateKey"),
        }
    }
}

/// Everything needed to open one authenticated connection.
///
/// `Debug` lists the port, the timeout, and the kind of credentials. It omits the host name, the user name,
/// and the secret values.
pub struct ConnectOptions {
    pub(crate) host: String,
    pub(crate) port: u16,
    pub(crate) username: String,
    pub(crate) credentials: Credentials,
    pub(crate) timeout: Duration,
}

impl ConnectOptions {
    /// Options for `username` at `host:port`, with the default timeout.
    ///
    /// The host name and the user name are kept in memory. They are not secret, but they are never logged.
    pub fn new(
        host: impl Into<String>,
        port: u16,
        username: impl Into<String>,
        credentials: Credentials,
    ) -> Self {
        Self {
            host: host.into(),
            port,
            username: username.into(),
            credentials,
            timeout: DEFAULT_CONNECT_TIMEOUT,
        }
    }

    /// Replaces the connect timeout.
    #[must_use]
    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }
}

impl fmt::Debug for ConnectOptions {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ConnectOptions")
            .field("port", &self.port)
            .field("timeout", &self.timeout)
            .field("credentials", &self.credentials)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_omits_the_password_host_and_user() {
        let options = ConnectOptions::new(
            "secret-host.example",
            2222,
            "secret-user",
            Credentials::Password(SecretString::new("sentinel-password".to_owned())),
        );
        let rendered = format!("{options:?}");
        assert!(rendered.contains("Credentials::Password"));
        assert!(!rendered.contains("sentinel"));
        assert!(!rendered.contains("secret-host"));
        assert!(!rendered.contains("secret-user"));
    }

    #[test]
    fn debug_of_a_key_omits_the_pem_and_passphrase() {
        let credentials = Credentials::PrivateKey {
            pem: SecretBytes::new(b"sentinel-pem".to_vec()),
            passphrase: Some(SecretString::new("sentinel-pass".to_owned())),
        };
        let rendered = format!("{credentials:?}");
        assert_eq!(rendered, "Credentials::PrivateKey");
    }
}
