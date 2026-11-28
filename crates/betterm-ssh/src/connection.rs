use core::fmt;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use russh::client::{self, Handle};
use tokio::sync::mpsc;

use crate::shell::{self, SessionEvent};
use crate::subsystem::SubsystemStream;
use crate::{ConnectOptions, HostKeyVerifier, ShellSession, SshError};

mod auth;
mod channel;
mod handler;

use self::auth::authenticate;
use self::channel::{await_reply, map_channel_error};
use self::handler::{Refusal, map_connect_error};

/// The handler of a connection. The shell and the subsystem stream hold it, so the connection stays open while
/// either runs.
pub(crate) use self::handler::ClientHandler;

/// The terminal type requested for the PTY.
const TERMINAL_TYPE: &str = "xterm-256color";
/// Keepalives catch a dead peer on an idle shell. After `KEEPALIVE_MAX` probes go unanswered, russh ends the
/// connection.
const KEEPALIVE_INTERVAL: Duration = Duration::from_secs(30);
const KEEPALIVE_MAX: usize = 3;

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
        let handler = ClientHandler::new(host.clone(), port, verifier, Arc::clone(&refusal));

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
