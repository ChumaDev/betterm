use core::fmt;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use betterm_secret::{SecretBytes, SecretString};
use russh::client::{self, AuthResult, Handle, Handler, Msg};
use russh::keys::{PrivateKey, PrivateKeyWithHashAlg, decode_secret_key};
use russh::{Channel, ChannelMsg, Error as RusshError};
use tokio::sync::mpsc;

use crate::shell::{self, SessionEvent};
use crate::subsystem::SubsystemStream;
use crate::{
    ConnectOptions, Credentials, HostKey, HostKeyStatus, HostKeyVerifier, ShellSession, SshError,
};

/// The terminal type requested for the PTY.
const TERMINAL_TYPE: &str = "xterm-256color";
/// Keepalives catch a dead peer on an idle shell. After `KEEPALIVE_MAX` probes go unanswered, russh ends the
/// connection.
const KEEPALIVE_INTERVAL: Duration = Duration::from_secs(30);
const KEEPALIVE_MAX: usize = 3;

/// The reason a host key was refused during the handshake.
///
/// russh reports a refused key only as a generic error, so the handler stores the reason here and `connect`
/// reads it back.
type Refusal = Arc<Mutex<Option<SshError>>>;

/// An authenticated SSH connection to one host.
///
/// [`SshConnection::connect`] makes it. [`SshConnection::open_shell`] consumes it and runs one shell on it. The
/// connection closes when that shell closes.
pub struct SshConnection {
    handle: Handle<ClientHandler>,
}

impl fmt::Debug for SshConnection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SshConnection").finish_non_exhaustive()
    }
}

impl SshConnection {
    /// Connects to the host, verifies its key, and authenticates.
    ///
    /// The host key is checked during the handshake, before any credential is sent. A key that is not trusted
    /// stops the connection with [`SshError::HostKeyUnknown`] or [`SshError::HostKeyChanged`]. The credentials
    /// are consumed, so their secret values are dropped when this returns, whether or not authentication
    /// succeeds.
    ///
    /// # Errors
    ///
    /// Returns a host key error when the verifier does not trust the key. Returns [`SshError::AuthFailed`] when
    /// the server refuses the credentials, and [`SshError::InvalidKey`] when the private key cannot be read.
    /// Returns [`SshError::Unreachable`] when the name lookup, the TCP connection, the handshake, or the timeout
    /// fails. Any other protocol failure returns [`SshError::Protocol`].
    pub async fn connect(
        options: ConnectOptions,
        verifier: Arc<dyn HostKeyVerifier>,
    ) -> Result<Self, SshError> {
        let ConnectOptions {
            host,
            port,
            username,
            credentials,
            timeout,
        } = options;
        let refusal: Refusal = Arc::new(Mutex::new(None));
        let config = Arc::new(client::Config {
            keepalive_interval: Some(KEEPALIVE_INTERVAL),
            keepalive_max: KEEPALIVE_MAX,
            ..client::Config::default()
        });
        let handler = ClientHandler {
            host: host.clone(),
            port,
            verifier,
            refusal: Arc::clone(&refusal),
        };

        let attempt = async {
            let mut handle = client::connect(config, (host.as_str(), port), handler)
                .await
                .map_err(|error| map_connect_error(&refusal, error))?;
            authenticate(&mut handle, username, credentials).await?;
            Ok::<_, SshError>(handle)
        };
        let handle = tokio::time::timeout(timeout, attempt)
            .await
            .map_err(|_| SshError::Unreachable)??;
        Ok(Self { handle })
    }

    /// Opens a terminal shell in a PTY of `cols` by `rows` characters.
    ///
    /// The returned receiver yields the output in order. It ends with one [`SessionEvent::Closed`], after which
    /// no event arrives. Keep draining the receiver, because a full buffer slows the remote side. Dropping the
    /// receiver closes the shell.
    ///
    /// # Errors
    ///
    /// Returns [`SshError::InvalidInput`] for a zero size. Returns [`SshError::Protocol`] when the server refuses
    /// the channel, the PTY, or the shell. Returns [`SshError::Closed`] when the connection ends first.
    pub async fn open_shell(
        self,
        cols: u32,
        rows: u32,
    ) -> Result<(ShellSession, mpsc::Receiver<SessionEvent>), SshError> {
        if cols == 0 || rows == 0 {
            return Err(SshError::InvalidInput);
        }
        let handle = self.handle;
        let mut channel = handle
            .channel_open_session()
            .await
            .map_err(map_channel_error)?;
        let mut early = Vec::new();

        channel
            .request_pty(true, TERMINAL_TYPE, cols, rows, 0, 0, &[])
            .await
            .map_err(map_channel_error)?;
        await_reply(&mut channel, &mut early).await?;

        channel
            .request_shell(true)
            .await
            .map_err(map_channel_error)?;
        await_reply(&mut channel, &mut early).await?;

        let (read, write) = channel.split();
        Ok(shell::spawn(handle, read, write, early))
    }

    /// Starts the subsystem `name`, such as `sftp`, on a new channel, and returns the channel as a byte stream.
    ///
    /// The stream keeps the connection open. Dropping it closes the channel and then the connection. The stream
    /// carries bytes only, so the protocol of the subsystem runs on top of it.
    ///
    /// # Errors
    ///
    /// Returns [`SshError::Protocol`] when the server refuses the subsystem, or when it sends data before it
    /// confirms the request. Returns [`SshError::Closed`] when the connection ends first.
    pub async fn open_subsystem(self, name: &str) -> Result<SubsystemStream, SshError> {
        let handle = self.handle;
        let mut channel = handle
            .channel_open_session()
            .await
            .map_err(map_channel_error)?;
        let mut early = Vec::new();

        channel
            .request_subsystem(true, name)
            .await
            .map_err(map_channel_error)?;
        await_reply(&mut channel, &mut early).await?;
        // The subsystem's protocol starts only after the client speaks, so data before the reply is refused.
        if !early.is_empty() {
            return Err(SshError::Protocol);
        }

        Ok(SubsystemStream::new(handle, channel.into_stream()))
    }
}

/// The client side of the handshake. russh calls `check_server_key` with the presented host key.
pub(crate) struct ClientHandler {
    host: String,
    port: u16,
    verifier: Arc<dyn HostKeyVerifier>,
    refusal: Refusal,
}

impl ClientHandler {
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

/// Authenticates with `credentials`. The credentials are consumed here, so the secret values are dropped when
/// this returns.
async fn authenticate(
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
fn decode_private_key(
    pem: &SecretBytes,
    passphrase: Option<&SecretString>,
) -> Result<PrivateKey, SshError> {
    let text = core::str::from_utf8(pem.expose_secret()).map_err(|_| SshError::InvalidKey)?;
    decode_secret_key(text, passphrase.map(SecretString::expose_secret))
        .map_err(|_| SshError::InvalidKey)
}

/// Waits for the reply to the last channel request. Output that arrives before the reply is kept, so the reader
/// can send it first.
async fn await_reply(
    channel: &mut Channel<Msg>,
    early: &mut Vec<SessionEvent>,
) -> Result<(), SshError> {
    loop {
        match channel.wait().await {
            Some(ChannelMsg::Success) => return Ok(()),
            Some(ChannelMsg::Failure) => return Err(SshError::Protocol),
            Some(ChannelMsg::Data { data }) => early.push(SessionEvent::Output(data.to_vec())),
            Some(ChannelMsg::ExtendedData { data, .. }) => {
                early.push(SessionEvent::Output(data.to_vec()));
            }
            Some(ChannelMsg::Eof | ChannelMsg::Close) | None => return Err(SshError::Closed),
            Some(_) => {}
        }
    }
}

/// Maps a failure from `client::connect`. A key refusal that the handler recorded takes precedence, because
/// russh reports every refused key as the same generic error.
fn map_connect_error(refusal: &Refusal, error: RusshError) -> SshError {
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

/// Maps a failure from a channel or an authentication request.
fn map_channel_error(error: RusshError) -> SshError {
    match error {
        RusshError::SendError | RusshError::Disconnect | RusshError::HUP => SshError::Closed,
        _ => SshError::Protocol,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host_key::{UNIT_KEY_FINGERPRINT, UNIT_KEY_LINE};

    /// Answers every presented key with one fixed status.
    struct Fixed(HostKeyStatus);

    impl HostKeyVerifier for Fixed {
        fn verify(&self, _host: &str, _port: u16, _presented: &HostKey) -> HostKeyStatus {
            self.0.clone()
        }
    }

    /// Runs the handler's key check on the fixture key. Returns whether the key was accepted and the reason
    /// recorded for a refusal.
    async fn check_with(status: HostKeyStatus) -> (bool, Option<SshError>) {
        let refusal: Refusal = Arc::new(Mutex::new(None));
        let mut handler = ClientHandler {
            host: "unit.invalid".to_owned(),
            port: 2222,
            verifier: Arc::new(Fixed(status)),
            refusal: Arc::clone(&refusal),
        };
        let key = russh::keys::PublicKey::from_openssh(UNIT_KEY_LINE).expect("fixture key parses");
        let presented = russh::keys::PublicKeyOrCertificate::PublicKey {
            key,
            hash_alg: None,
        };
        let accepted = handler
            .check_server_key(&presented)
            .await
            .expect("the check itself does not fail");
        let recorded = refusal.lock().expect("refusal lock").clone();
        (accepted, recorded)
    }

    #[tokio::test]
    async fn a_trusted_key_is_accepted_without_a_refusal() {
        assert_eq!(check_with(HostKeyStatus::Trusted).await, (true, None));
    }

    #[tokio::test]
    async fn an_unknown_key_is_refused_with_its_fingerprint() {
        let status = HostKeyStatus::Unknown {
            fingerprint: UNIT_KEY_FINGERPRINT.to_owned(),
        };
        assert_eq!(
            check_with(status).await,
            (
                false,
                Some(SshError::HostKeyUnknown {
                    fingerprint: UNIT_KEY_FINGERPRINT.to_owned()
                })
            )
        );
    }

    #[tokio::test]
    async fn an_unknown_verdict_naming_another_key_is_rejected() {
        let status = HostKeyStatus::Unknown {
            fingerprint: "SHA256:someone-else".to_owned(),
        };
        assert_eq!(
            check_with(status).await,
            (false, Some(SshError::HostKeyRejected))
        );
    }

    #[tokio::test]
    async fn a_changed_key_is_refused_as_changed() {
        let status = HostKeyStatus::Changed {
            expected_fingerprint: "SHA256:stored".to_owned(),
        };
        assert_eq!(
            check_with(status).await,
            (
                false,
                Some(SshError::HostKeyChanged {
                    fingerprint: UNIT_KEY_FINGERPRINT.to_owned()
                })
            )
        );
    }

    #[tokio::test]
    async fn a_rejected_key_is_refused() {
        assert_eq!(
            check_with(HostKeyStatus::Reject).await,
            (false, Some(SshError::HostKeyRejected))
        );
    }

    #[test]
    fn channel_errors_map_to_closed_or_protocol() {
        assert_eq!(map_channel_error(RusshError::HUP), SshError::Closed);
        assert_eq!(map_channel_error(RusshError::Version), SshError::Protocol);
    }
}
