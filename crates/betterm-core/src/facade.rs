use core::fmt;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use betterm_secret::SecretBytes;
use betterm_ssh::{SshConnection, SshError};
use tokio::sync::mpsc;
use uuid::Uuid;

use crate::error::{CoreError, ErrorCode};
use crate::host::{HostInput, HostStore, HostView};
use crate::known_hosts::{ConnectVerifier, KnownHosts};
use crate::session::{
    SessionEntry, SessionEventView, SessionState, Sessions, forward, locked, state_event,
};

/// Events buffered between the forwarders and the UI. When the buffer is full, the forwarders wait, and SSH flow
/// control slows the remote side.
const EVENT_BUFFER: usize = 256;

/// The API surface for the UI layer. The Tauri shell calls its methods, one per IPC command.
///
/// Ids are UUID strings. An id that names nothing, or is not a UUID, is `not-found`. Methods that open a session
/// or write to one are `async`, so they need a Tokio runtime. Holds the hosts, the known hosts, and the open
/// sessions in memory.
pub struct Betterm {
    hosts: Mutex<HostStore>,
    /// The fingerprint from the last `host-key-unknown` error for each host. A `trust_host_key` connect uses it.
    pending_trust: Mutex<HashMap<Uuid, String>>,
    known_hosts: Arc<KnownHosts>,
    sessions: Sessions,
    events_tx: mpsc::Sender<SessionEventView>,
    events_rx: Mutex<Option<mpsc::Receiver<SessionEventView>>>,
}

impl fmt::Debug for Betterm {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Betterm").finish_non_exhaustive()
    }
}

impl Default for Betterm {
    fn default() -> Self {
        Self::new()
    }
}

impl Betterm {
    /// Creates an API with no hosts, no known hosts, and no sessions.
    #[must_use]
    pub fn new() -> Self {
        let (events_tx, events_rx) = mpsc::channel(EVENT_BUFFER);
        Self {
            hosts: Mutex::new(HostStore::default()),
            pending_trust: Mutex::new(HashMap::new()),
            known_hosts: Arc::new(KnownHosts::default()),
            sessions: Arc::new(Mutex::new(HashMap::new())),
            events_tx,
            events_rx: Mutex::new(Some(events_rx)),
        }
    }

    /// Takes the session event receiver. It returns `Some` once, and the shell forwards events into it. The
    /// receiver must be drained: while it is full, output waits.
    #[must_use]
    pub fn event_receiver(&self) -> Option<mpsc::Receiver<SessionEventView>> {
        locked(&self.events_rx).take()
    }

    /// Lists the hosts in id order.
    #[must_use]
    pub fn list_hosts(&self) -> Vec<HostView> {
        locked(&self.hosts).list()
    }

    /// Stores a host and returns its view.
    ///
    /// # Errors
    ///
    /// Returns `invalid-input` when a field cannot connect, such as an empty host name or a port of zero.
    pub fn add_host(&self, input: HostInput) -> Result<HostView, CoreError> {
        locked(&self.hosts).add(input)
    }

    /// Removes a host and drops its secrets. Its known-host key stays, and so do its open sessions.
    ///
    /// # Errors
    ///
    /// Returns `not-found` when no host has that id.
    pub fn remove_host(&self, host_id: &str) -> Result<(), CoreError> {
        let host = parse_id(host_id)?;
        locked(&self.hosts).remove(host)?;
        locked(&self.pending_trust).remove(&host);
        Ok(())
    }

    /// Connects to a host and opens its shell. It returns the session id.
    ///
    /// With `trust_host_key` false, an unknown host key fails with `host-key-unknown`, whose detail is the
    /// fingerprint. The UI asks the user to confirm it and calls again with `trust_host_key` true. That call stores
    /// the key only when it has the fingerprint the failure named. A changed key is `host-key-changed`, a hard
    /// block.
    ///
    /// Session events for this connect can arrive before the returned id reaches the UI. The UI should hold an
    /// event whose session id it does not know yet.
    ///
    /// # Errors
    ///
    /// Returns `not-found` for an unknown host, `invalid-input` for a zero size, and the code for the failure
    /// otherwise.
    pub async fn connect(
        &self,
        host_id: &str,
        trust_host_key: bool,
        cols: u32,
        rows: u32,
    ) -> Result<String, CoreError> {
        let host = parse_id(host_id)?;
        if cols == 0 || rows == 0 {
            return Err(CoreError::of(ErrorCode::InvalidInput));
        }
        let options = locked(&self.hosts).connect_options(host)?;
        // The fingerprint is consumed here, so one confirmation covers one attempt.
        let confirmed = if trust_host_key {
            locked(&self.pending_trust).remove(&host)
        } else {
            None
        };

        let session = Uuid::now_v7();
        let session_id = session.to_string();
        self.emit(state_event(&session_id, SessionState::Connecting, None))
            .await;

        let verifier = Arc::new(ConnectVerifier::new(
            Arc::clone(&self.known_hosts),
            confirmed,
        ));
        let connection = match SshConnection::connect(options, verifier).await {
            Ok(connection) => connection,
            Err(error) => {
                if let SshError::HostKeyUnknown { fingerprint } = &error {
                    locked(&self.pending_trust).insert(host, fingerprint.clone());
                }
                return Err(self.fail(&session_id, error).await);
            }
        };

        let (shell, shell_events) = match connection.open_shell(cols, rows).await {
            Ok(opened) => opened,
            Err(error) => return Err(self.fail(&session_id, error).await),
        };
        locked(&self.sessions).insert(session, SessionEntry { shell: Some(shell) });
        self.emit(state_event(&session_id, SessionState::Connected, None))
            .await;
        tokio::spawn(forward(
            session,
            session_id.clone(),
            shell_events,
            self.events_tx.clone(),
            Arc::clone(&self.sessions),
        ));
        Ok(session_id)
    }

    /// Writes input to a session's terminal. `data_b64` is the base64 of the bytes.
    ///
    /// # Errors
    ///
    /// Returns `not-found` for an unknown session, `session-closed` after the shell ended, and `invalid-input`
    /// for bad base64.
    pub async fn session_write(&self, session_id: &str, data_b64: &str) -> Result<(), CoreError> {
        let session = parse_id(session_id)?;
        // Typed input can hold a password, so it stays secret until it is sent.
        let data = SecretBytes::new(
            STANDARD
                .decode(data_b64)
                .map_err(|_| CoreError::of(ErrorCode::InvalidInput))?,
        );
        let shell = live_shell(&self.sessions, session)?;
        shell
            .write(data.expose_secret())
            .await
            .map_err(CoreError::from)
    }

    /// Resizes a session's terminal to `cols` by `rows` characters.
    ///
    /// # Errors
    ///
    /// Returns `not-found` for an unknown session, `session-closed` after the shell ended, and `invalid-input`
    /// for a zero size.
    pub async fn session_resize(
        &self,
        session_id: &str,
        cols: u32,
        rows: u32,
    ) -> Result<(), CoreError> {
        let session = parse_id(session_id)?;
        let shell = live_shell(&self.sessions, session)?;
        shell.resize(cols, rows).await.map_err(CoreError::from)
    }

    /// Closes a session and removes it. Closing a session whose shell already ended removes it too.
    ///
    /// # Errors
    ///
    /// Returns `not-found` for an unknown session.
    pub async fn session_close(&self, session_id: &str) -> Result<(), CoreError> {
        let session = parse_id(session_id)?;
        let entry = locked(&self.sessions)
            .remove(&session)
            .ok_or_else(|| CoreError::of(ErrorCode::NotFound))?;
        if let Some(shell) = entry.shell {
            shell.close().await.map_err(CoreError::from)?;
        }
        Ok(())
    }

    /// Sends one event. Without a receiver the event is dropped.
    async fn emit(&self, event: SessionEventView) {
        let _ = self.events_tx.send(event).await;
    }

    /// Reports a failed connect as an `error` state and returns its error.
    async fn fail(&self, session_id: &str, error: SshError) -> CoreError {
        let core = CoreError::from(error);
        self.emit(state_event(
            session_id,
            SessionState::Error,
            Some(core.code()),
        ))
        .await;
        core
    }
}

/// Parses an id from the UI. Anything that is not a UUID names nothing, so it is `not-found`.
fn parse_id(text: &str) -> Result<Uuid, CoreError> {
    Uuid::parse_str(text).map_err(|_| CoreError::of(ErrorCode::NotFound))
}

/// The shell of a session that is still open. The lock is released before the caller awaits.
fn live_shell(sessions: &Sessions, session: Uuid) -> Result<betterm_ssh::ShellSession, CoreError> {
    let table = locked(sessions);
    match table.get(&session) {
        None => Err(CoreError::of(ErrorCode::NotFound)),
        Some(SessionEntry { shell: None }) => Err(CoreError::of(ErrorCode::SessionClosed)),
        Some(SessionEntry { shell: Some(shell) }) => Ok(shell.clone()),
    }
}

#[cfg(test)]
mod tests {
    use betterm_secret::SecretString;

    use super::*;
    use crate::host::HostAuth;

    /// A port where nothing listens, so the connect is refused at once.
    const CLOSED_PORT: u16 = 1;

    fn input_for(port: u16) -> HostInput {
        HostInput {
            name: "unit".to_owned(),
            group: None,
            hostname: "127.0.0.1".to_owned(),
            port,
            username: "unit-user".to_owned(),
            tags: vec![],
            auth: HostAuth::Password(SecretString::new("unit-password".to_owned())),
        }
    }

    #[test]
    fn a_host_round_trips_through_the_api() {
        let betterm = Betterm::new();
        let view = betterm.add_host(input_for(22)).expect("valid input");
        assert_eq!(betterm.list_hosts(), vec![view.clone()]);
        betterm.remove_host(&view.id).expect("the host exists");
        assert!(betterm.list_hosts().is_empty());
    }

    #[test]
    fn removing_an_unknown_or_malformed_id_is_not_found() {
        let betterm = Betterm::new();
        for id in ["not-a-uuid", &Uuid::nil().to_string()] {
            let error = betterm.remove_host(id).expect_err("nothing has that id");
            assert_eq!(error.code(), ErrorCode::NotFound);
        }
    }

    #[test]
    fn the_event_receiver_can_be_taken_once() {
        let betterm = Betterm::new();
        assert!(betterm.event_receiver().is_some());
        assert!(betterm.event_receiver().is_none());
    }

    #[test]
    fn debug_output_names_no_host() {
        let betterm = Betterm::new();
        betterm.add_host(input_for(22)).expect("valid input");
        let rendered = format!("{betterm:?}");
        assert!(!rendered.contains("127.0.0.1"));
        assert!(!rendered.contains("unit-password"));
    }

    #[tokio::test]
    async fn connect_to_an_unknown_host_is_not_found() {
        let betterm = Betterm::new();
        let error = betterm
            .connect(&Uuid::nil().to_string(), false, 80, 24)
            .await
            .expect_err("no such host");
        assert_eq!(error.code(), ErrorCode::NotFound);
    }

    #[tokio::test]
    async fn connect_refuses_a_zero_size_before_it_connects() {
        let betterm = Betterm::new();
        let view = betterm
            .add_host(input_for(CLOSED_PORT))
            .expect("valid input");
        let error = betterm
            .connect(&view.id, false, 0, 24)
            .await
            .expect_err("zero columns");
        assert_eq!(error.code(), ErrorCode::InvalidInput);
    }

    #[tokio::test]
    async fn a_refused_connect_is_unreachable_and_reports_an_error_state() {
        let betterm = Betterm::new();
        let mut events = betterm.event_receiver().expect("the receiver is free");
        let view = betterm
            .add_host(input_for(CLOSED_PORT))
            .expect("valid input");

        let error = betterm
            .connect(&view.id, false, 80, 24)
            .await
            .expect_err("nothing listens on the port");
        assert_eq!(error.code(), ErrorCode::Unreachable);
        assert_eq!(error.detail(), None);

        let first = events.recv().await.expect("connecting is sent");
        assert!(matches!(
            first,
            SessionEventView::State {
                state: SessionState::Connecting,
                code: None,
                ..
            }
        ));
        let second = events.recv().await.expect("the failure is sent");
        assert!(matches!(
            second,
            SessionEventView::State {
                state: SessionState::Error,
                code: Some(ErrorCode::Unreachable),
                ..
            }
        ));
    }

    #[tokio::test]
    async fn session_calls_on_an_unknown_session_are_not_found() {
        let betterm = Betterm::new();
        let unknown = Uuid::nil().to_string();
        let write = betterm
            .session_write(&unknown, "aGk=")
            .await
            .expect_err("no session");
        assert_eq!(write.code(), ErrorCode::NotFound);
        let resize = betterm
            .session_resize(&unknown, 80, 24)
            .await
            .expect_err("no session");
        assert_eq!(resize.code(), ErrorCode::NotFound);
        let close = betterm
            .session_close(&unknown)
            .await
            .expect_err("no session");
        assert_eq!(close.code(), ErrorCode::NotFound);
        let malformed = betterm
            .session_write("not-a-uuid", "")
            .await
            .expect_err("malformed");
        assert_eq!(malformed.code(), ErrorCode::NotFound);
    }

    #[test]
    fn the_api_is_shareable_across_threads() {
        fn assert_send_sync<T: Send + Sync>() {}
        assert_send_sync::<Betterm>();
    }

    #[test]
    fn the_async_commands_produce_send_futures() {
        // The Tauri shell runs commands on its runtime, which needs `Send` futures. A std mutex guard held across
        // an await would make these futures `!Send`, so this test fails to compile.
        fn assert_send<T: Send>(_future: &T) {}
        let betterm = Betterm::new();
        assert_send(&betterm.connect("id", false, 80, 24));
        assert_send(&betterm.session_write("id", "aGk="));
        assert_send(&betterm.session_resize("id", 80, 24));
        assert_send(&betterm.session_close("id"));
    }

    #[test]
    fn a_session_entry_whose_shell_ended_is_session_closed() {
        let sessions: Sessions = Arc::new(Mutex::new(HashMap::new()));
        let session = Uuid::now_v7();
        locked(&sessions).insert(session, SessionEntry { shell: None });
        let error = live_shell(&sessions, session).expect_err("the shell ended");
        assert_eq!(error.code(), ErrorCode::SessionClosed);
    }
}
