//! Authentication with the login methods of a connection, in the order they were given. A method that the server
//! refuses, or that is not available here, passes to the next one. The secret values of a method are dropped when
//! its attempt ends.

use std::sync::Arc;

use betterm_secret::{SecretBytes, SecretString};
use russh::client::{AuthResult, Handle};
use russh::keys::{HashAlg, PrivateKey, PrivateKeyWithHashAlg, decode_secret_key};

use super::channel::map_channel_error;
use super::handler::ClientHandler;
use crate::{Credentials, SshError};

#[cfg(unix)]
use russh::AgentAuthError;
#[cfg(unix)]
use russh::keys::agent::AgentIdentity;
#[cfg(unix)]
use russh::keys::agent::client::AgentClient;

/// Tries the login methods in order. Returns as soon as the server accepts one.
///
/// # Errors
///
/// Returns [`SshError::AuthFailed`] when no method is accepted. Returns [`SshError::InvalidKey`] when a key cannot
/// be read, which stops the attempts, so the cause is reported. Returns [`SshError::Closed`] when the connection
/// ends during an attempt. Returns [`SshError::Protocol`] when the agent is present but broken.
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
            let outcome = handle
                .authenticate_password(username.to_owned(), copy)
                .await;
            accepted(handle, outcome)
        }
        Credentials::PrivateKey { pem, passphrase } => {
            let key = decode_private_key(&pem, passphrase.as_ref())?;
            drop(passphrase);
            drop(pem);
            let hash_alg = if key.algorithm().is_rsa() {
                rsa_hash_alg(handle).await?
            } else {
                None
            };
            let outcome = handle
                .authenticate_publickey(
                    username.to_owned(),
                    PrivateKeyWithHashAlg::new(Arc::new(key), hash_alg),
                )
                .await;
            accepted(handle, outcome)
        }
    }
}

/// Maps the answer of one password or key attempt.
fn accepted(
    handle: &Handle<ClientHandler>,
    outcome: Result<AuthResult, russh::Error>,
) -> Result<bool, SshError> {
    match outcome {
        Ok(AuthResult::Success) => Ok(true),
        Ok(AuthResult::Failure { .. }) => ensure_connected(handle).map(|()| false),
        Err(error) => Err(map_channel_error(error)),
    }
}

/// A failure that comes back on a connection that has ended is not a refusal. russh reports a closed reply channel as
/// a failure with no methods left, and the state of the handle tells the two apart.
fn ensure_connected(handle: &Handle<ClientHandler>) -> Result<(), SshError> {
    if handle.is_closed() {
        Err(SshError::Closed)
    } else {
        Ok(())
    }
}

/// The hash that an RSA key signs with, as the server supports it. The answer is the same for every RSA key, so a
/// caller asks once per attempt, and only when it has an RSA key.
async fn rsa_hash_alg(handle: &Handle<ClientHandler>) -> Result<Option<HashAlg>, SshError> {
    Ok(handle
        .best_supported_rsa_hash()
        .await
        .map_err(map_channel_error)?
        .flatten())
}

/// Offers the keys of the SSH agent in turn, plain keys and certificates alike. Returns `Ok(false)` when there is no
/// agent, or when it holds no identity the server accepts, so the next method is tried. A socket that exists but
/// does not answer, or an agent that cannot list its keys, is a broken agent and stops the attempts.
#[cfg(unix)]
async fn agent_login(handle: &mut Handle<ClientHandler>, username: &str) -> Result<bool, SshError> {
    let mut agent = match AgentClient::connect_env().await {
        Ok(agent) => agent,
        // No SSH_AUTH_SOCK, or no socket at the path it names: there is no agent, so the method is not available.
        Err(russh::keys::Error::EnvVar(_) | russh::keys::Error::BadAuthSock) => return Ok(false),
        Err(_) => return Err(SshError::Protocol),
    };
    let identities = agent
        .request_identities()
        .await
        .map_err(|_| SshError::Protocol)?;

    // The RSA hash is the same for every RSA identity, so it is asked for once, and only when one appears.
    let mut rsa_hash = None;
    for identity in identities {
        let hash_alg = if identity.public_key().algorithm().is_rsa() {
            match rsa_hash {
                Some(hash) => hash,
                None => {
                    let hash = rsa_hash_alg(handle).await?;
                    rsa_hash = Some(hash);
                    hash
                }
            }
        } else {
            None
        };
        let outcome = match identity {
            AgentIdentity::PublicKey { key, .. } => {
                handle
                    .authenticate_publickey_with(username.to_owned(), key, hash_alg, &mut agent)
                    .await
            }
            // A certificate is offered as a certificate. Offering its plain key would not match the agent's entry,
            // because the agent holds the certificate blob.
            AgentIdentity::Certificate { certificate, .. } => {
                handle
                    .authenticate_certificate_with(
                        username.to_owned(),
                        certificate,
                        hash_alg,
                        &mut agent,
                    )
                    .await
            }
        };
        match outcome {
            Ok(AuthResult::Success) => return Ok(true),
            Ok(AuthResult::Failure { .. }) => ensure_connected(handle)?,
            // The agent could not sign with this identity, so it is skipped. A closed connection ends the attempt.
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
