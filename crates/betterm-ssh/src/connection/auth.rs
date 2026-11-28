//! Authentication with the login methods of a connection, in the order they were given. A method that the server
//! refuses, or that is not available here, passes to the next one. The secret values of a method are dropped when
//! its attempt ends.

use std::sync::Arc;

use betterm_secret::{SecretBytes, SecretString};
use russh::AgentAuthError;
use russh::client::{AuthResult, Handle};
use russh::keys::agent::client::AgentClient;
use russh::keys::{PrivateKey, PrivateKeyWithHashAlg, decode_secret_key};

use super::channel::map_channel_error;
use super::handler::ClientHandler;
use crate::{Credentials, SshError};

/// Tries the login methods in order. Returns as soon as the server accepts one.
///
/// # Errors
///
/// Returns [`SshError::AuthFailed`] when no method is accepted. Returns [`SshError::InvalidKey`] when a key cannot
/// be read, which stops the attempts, so the cause is reported. Returns [`SshError::Closed`] when the connection
/// ends during an attempt.
pub(super) async fn authenticate(
    handle: &mut Handle<ClientHandler>,
    username: String,
    methods: Vec<Credentials>,
) -> Result<(), SshError> {
    for method in methods {
        if try_method(handle, &username, method).await? {
            return Ok(());
        }
    }
    Err(SshError::AuthFailed)
}

/// Makes one attempt. Returns `Ok(true)` when the server accepts it, and `Ok(false)` when the server refuses it or
/// the method is not available.
async fn try_method(
    handle: &mut Handle<ClientHandler>,
    username: &str,
    method: Credentials,
) -> Result<bool, SshError> {
    match method {
        Credentials::Agent => agent_login(handle, username).await,
        Credentials::Password(password) => {
            // russh takes an owned String, so one plain copy is made for it. That copy is not zeroized when
            // russh drops it. The secret itself is zeroized when `password` is dropped here.
            let copy = password.expose_secret().to_owned();
            drop(password);
            accepted(
                handle
                    .authenticate_password(username.to_owned(), copy)
                    .await,
            )
        }
        Credentials::PrivateKey { pem, passphrase } => {
            let key = decode_private_key(&pem, passphrase.as_ref())?;
            drop(passphrase);
            drop(pem);
            let hash_alg = rsa_hash_alg(handle, key.algorithm().is_rsa()).await?;
            accepted(
                handle
                    .authenticate_publickey(
                        username.to_owned(),
                        PrivateKeyWithHashAlg::new(Arc::new(key), hash_alg),
                    )
                    .await,
            )
        }
    }
}

/// Maps the answer of one password or key attempt.
fn accepted(outcome: Result<AuthResult, russh::Error>) -> Result<bool, SshError> {
    match outcome {
        Ok(AuthResult::Success) => Ok(true),
        Ok(AuthResult::Failure { .. }) => Ok(false),
        Err(error) => Err(map_channel_error(error)),
    }
}

/// The hash an RSA key signs with, as the server supports it. Other key types take no hash.
async fn rsa_hash_alg(
    handle: &Handle<ClientHandler>,
    is_rsa: bool,
) -> Result<Option<russh::keys::HashAlg>, SshError> {
    if !is_rsa {
        return Ok(None);
    }
    Ok(handle
        .best_supported_rsa_hash()
        .await
        .map_err(|_| SshError::Protocol)?
        .flatten())
}

/// Offers the keys of the SSH agent in turn. Returns `Ok(false)` when there is no agent, or when it holds no key the
/// server accepts, so the next method is tried.
#[cfg(unix)]
async fn agent_login(handle: &mut Handle<ClientHandler>, username: &str) -> Result<bool, SshError> {
    let Ok(mut agent) = AgentClient::connect_env().await else {
        return Ok(false);
    };
    let Ok(identities) = agent.request_identities().await else {
        return Ok(false);
    };
    for identity in identities {
        let key = identity.public_key().into_owned();
        let hash_alg = rsa_hash_alg(handle, key.algorithm().is_rsa()).await?;
        match handle
            .authenticate_publickey_with(username.to_owned(), key, hash_alg, &mut agent)
            .await
        {
            Ok(AuthResult::Success) => return Ok(true),
            Ok(AuthResult::Failure { .. }) => {}
            // The agent could not sign with this key, so the key is skipped. A closed connection ends the attempt.
            Err(AgentAuthError::Key(_)) => {}
            Err(AgentAuthError::Send(_)) => return Err(SshError::Closed),
        }
    }
    Ok(false)
}

/// The agent is not wired on this platform yet, so the method is not available.
#[cfg(not(unix))]
async fn agent_login(
    _handle: &mut Handle<ClientHandler>,
    _username: &str,
) -> Result<bool, SshError> {
    Ok(false)
}

/// Parses the PEM text of a private key. The text is read from the secret bytes in place, with no copy.
///
/// An encrypted key needs its passphrase. A wrong passphrase, a missing passphrase for an encrypted key, and a key
/// that does not parse all return [`SshError::InvalidKey`].
fn decode_private_key(
    pem: &SecretBytes,
    passphrase: Option<&SecretString>,
) -> Result<PrivateKey, SshError> {
    let text = core::str::from_utf8(pem.expose_secret()).map_err(|_| SshError::InvalidKey)?;
    decode_secret_key(text, passphrase.map(SecretString::expose_secret))
        .map_err(|_| SshError::InvalidKey)
}
