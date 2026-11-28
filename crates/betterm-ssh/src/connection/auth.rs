//! Authentication with a password or a private key. The secret values are dropped when the attempt ends.

use std::sync::Arc;

use betterm_secret::{SecretBytes, SecretString};
use russh::client::{AuthResult, Handle};
use russh::keys::{PrivateKey, PrivateKeyWithHashAlg, decode_secret_key};

use super::channel::map_channel_error;
use super::handler::ClientHandler;
use crate::{Credentials, SshError};

/// Authenticates with `credentials`. The credentials are consumed here, so the secret values are dropped when
/// this returns.
pub(super) async fn authenticate(
    handle: &mut Handle<ClientHandler>,
    username: String,
    credentials: Credentials,
) -> Result<(), SshError> {
    let outcome = match credentials {
        Credentials::Password(password) => {
            // russh takes an owned String, so one plain copy is made for it. That copy is not zeroized when
            // russh drops it. The secret itself is zeroized when `password` is dropped here.
            let copy = password.expose_secret().to_owned();
            drop(password);
            handle.authenticate_password(username, copy).await
        }
        Credentials::PrivateKey { pem, passphrase } => {
            let key = decode_private_key(&pem, passphrase.as_ref())?;
            drop(passphrase);
            drop(pem);
            let hash_alg = if key.algorithm().is_rsa() {
                handle
                    .best_supported_rsa_hash()
                    .await
                    .map_err(|_| SshError::Protocol)?
                    .flatten()
            } else {
                None
            };
            handle
                .authenticate_publickey(
                    username,
                    PrivateKeyWithHashAlg::new(Arc::new(key), hash_alg),
                )
                .await
        }
    };
    match outcome {
        Ok(AuthResult::Success) => Ok(()),
        Ok(AuthResult::Failure { .. }) => Err(SshError::AuthFailed),
        Err(error) => Err(map_channel_error(error)),
    }
}

/// Parses the PEM text of a private key. The text is read from the secret bytes in place, with no copy.
///
/// An encrypted key needs its passphrase. A wrong passphrase, a missing passphrase for an encrypted key, and a key
/// that does not parse all return [`SshError::InvalidKey`], and none of them reaches the server.
fn decode_private_key(
    pem: &SecretBytes,
    passphrase: Option<&SecretString>,
) -> Result<PrivateKey, SshError> {
    let text = core::str::from_utf8(pem.expose_secret()).map_err(|_| SshError::InvalidKey)?;
    decode_secret_key(text, passphrase.map(SecretString::expose_secret))
        .map_err(|_| SshError::InvalidKey)
}
