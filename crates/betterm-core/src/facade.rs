use core::fmt;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use betterm_secret::SecretBytes;
use betterm_sftp::{SftpClient, SftpError};
use betterm_ssh::{SshConnection, SshError};
use tokio::sync::mpsc;
use uuid::Uuid;

use crate::error::{CoreError, ErrorCode};
use crate::host::{HostInput, HostStore, HostView};
use crate::known_hosts::{ConnectVerifier, KnownHosts};
use crate::session::{
    SessionEntry, SessionEventView, SessionState, Sessions, forward, locked, state_event,
};
use crate::sftp::{SftpEntryView, SftpSessions};
use crate::ssh_import::{self, Environment, ImportResult};

/// Events buffered between the forwarders and the UI. When the buffer is full, the forwarders wait, and SSH flow
/// control slows the remote side.
const EVENT_BUFFER: usize = 256;

/// The API surface for the UI layer. The Tauri shell calls its methods, one per IPC command.
///
/// Ids are UUID strings. An id that names nothing, or is not a UUID, is `not-found`, except for an SFTP session id,
/// which is `sftp-closed`. Methods that open a session or write to one are `async`, so they need a Tokio runtime.
/// Holds the hosts, the known hosts, the open shells, and the open SFTP sessions in memory.
pub struct Betterm {
    hosts: Mutex<HostStore>,
    /// The fingerprint from the last `host-key-unknown` error for each host. A `trust_host_key` connect or SFTP open
    /// uses it.
    pending_trust: Mutex<HashMap<Uuid, String>>,
    known_hosts: Arc<KnownHosts>,
    sessions: Sessions,
    sftp: SftpSessions<SftpClient>,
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
            sftp: SftpSessions::default(),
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
    /// Returns `invalid-input` when a field cannot connect, such as an empty host name or a port of zero, and when
    /// `auth` is `None`. Only an update accepts `None`.
    pub fn add_host(&self, input: HostInput) -> Result<HostView, CoreError> {
        locked(&self.hosts).add(input)
    }

    /// Replaces the fields of a stored host and returns its view. An `auth` of `None` keeps the stored secret.
    /// Connections that are open keep the host they were made with.
    ///
    /// # Errors
    ///
    /// Returns `not-found` for an unknown host, and `invalid-input` for a field that cannot connect.
    pub fn update_host(&self, host_id: &str, input: HostInput) -> Result<HostView, CoreError> {
        let host = parse_id(host_id)?;
        let view = locked(&self.hosts).update(host, input)?;
        // The fingerprint of an earlier attempt named the old target, so it no longer applies.
        locked(&self.pending_trust).remove(&host);
        Ok(view)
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

    /// Imports the hosts of an OpenSSH config file. `path` names the file, and `None` names `.ssh/config` in the
    /// home directory of the local user. Each concrete `Host` alias becomes a host, with its key read from the
    /// identity file it names. An alias that is already stored under the same name and host name is left out. Every
    /// other alias that is not imported is listed in `skipped` with its reason.
    ///
    /// Key files are read here, and the bytes stay in secret types. No key is parsed or decrypted.
    ///
    /// # Errors
    ///
    /// Returns `not-found` when the file or the home directory is missing, `permission-denied` when the file cannot
    /// be read, and `invalid-input` for a path that is empty, a file that is too large, or a config with a bad
    /// `Port`. It also returns `invalid-input` when a host has no `User` line and the local user name is unknown.
    /// Nothing is added when the import fails.
    pub fn import_ssh_config(&self, path: Option<&str>) -> Result<ImportResult, CoreError> {
        let home = ssh_import::home_dir();
        let local_user = ssh_import::local_user_name();
        let config = ssh_import::config_path(path, home.as_deref())?;
        let text = ssh_import::read_config(&config)?;
        let env = Environment {
            home: home.as_deref(),
            local_user: local_user.as_deref(),
        };
        self.import_text(&text, &env)
    }

    /// Plans the import of a config text and adds its hosts. The plan reads the keys first, so an import that fails
    /// on a bad `Port` or a missing user adds nothing.
    fn import_text(&self, text: &str, env: &Environment<'_>) -> Result<ImportResult, CoreError> {
        let plan = ssh_import::plan(text, env, |alias, hostname| {
            locked(&self.hosts).has(alias, hostname)
        })?;
        // Every candidate is checked before any is stored, so an input that cannot be added adds nothing.
        for candidate in &plan.candidates {
            candidate.validate()?;
        }
        let mut imported = Vec::new();
        for candidate in plan.candidates {
            let mut hosts = locked(&self.hosts);
            // The check repeats under the lock, so two imports at once cannot store one host twice.
            if hosts.has(&candidate.name, &candidate.hostname) {
                continue;
            }
            imported.push(hosts.add(candidate)?);
        }
        Ok(ImportResult {
            imported,
            skipped: plan.skipped,
        })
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
        let verifier = self.verifier_for(host, trust_host_key);

        let session = Uuid::now_v7();
        let session_id = session.to_string();
        self.emit(state_event(&session_id, SessionState::Connecting, None))
            .await;

        let connection = match SshConnection::connect(options, verifier).await {
            Ok(connection) => connection,
            Err(error) => {
                if let SshError::HostKeyUnknown { fingerprint } = &error {
                    self.remember_fingerprint(host, fingerprint);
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

    /// Opens an SFTP session to a host. It makes its own SSH connection with the host's stored credentials and the
    /// same known-host rules as [`Betterm::connect`]. It returns the SFTP session id.
    ///
    /// `trust_host_key` works as it does for connect. A `host-key-unknown` failure carries the fingerprint, and a
    /// retry with `trust_host_key` true trusts only that fingerprint.
    ///
    /// # Errors
    ///
    /// Returns `not-found` for an unknown host, and the host key and authentication codes of connect. A failure of
    /// the SSH connection maps as it does for connect. A failed SFTP handshake is `sftp-failed` or `sftp-closed`.
    pub async fn sftp_open(
        &self,
        host_id: &str,
        trust_host_key: bool,
    ) -> Result<String, CoreError> {
        let host = parse_id(host_id)?;
        let options = locked(&self.hosts).connect_options(host)?;
        let verifier = self.verifier_for(host, trust_host_key);
        match SftpClient::connect(options, verifier).await {
            Ok(client) => Ok(self.sftp.insert(client)),
            Err(error) => {
                if let SftpError::Ssh(SshError::HostKeyUnknown { fingerprint }) = &error {
                    self.remember_fingerprint(host, fingerprint);
                }
                Err(CoreError::from(error))
            }
        }
    }

    /// The login folder of an SFTP session, as the server resolves it.
    ///
    /// # Errors
    ///
    /// Returns `sftp-closed` for a closed or unknown session, and `sftp-failed` when the server cannot resolve it.
    pub async fn sftp_home(&self, sftp_id: &str) -> Result<String, CoreError> {
        self.sftp.home(sftp_id).await
    }

    /// Lists the entries of a remote folder, sorted by name. The `.` and `..` entries are not listed.
    ///
    /// # Errors
    ///
    /// Returns `sftp-closed` for a closed or unknown session, `invalid-path` for an empty path, `not-found` when the
    /// folder is missing, and `permission-denied` when it cannot be read.
    pub async fn sftp_list(
        &self,
        sftp_id: &str,
        path: &str,
    ) -> Result<Vec<SftpEntryView>, CoreError> {
        self.sftp.list(sftp_id, path).await
    }

    /// Downloads a remote file to a local path. The file arrives whole or not at all.
    ///
    /// # Errors
    ///
    /// Returns `sftp-closed` for a closed or unknown session, `invalid-path` for an empty path, `not-found` for a
    /// missing file, `permission-denied`, and `sftp-failed` for a transfer that does not complete or a file over
    /// 64 MiB.
    pub async fn sftp_download(
        &self,
        sftp_id: &str,
        remote_path: &str,
        local_path: &str,
    ) -> Result<(), CoreError> {
        self.sftp.download(sftp_id, remote_path, local_path).await
    }

    /// Uploads a local file to a remote path, replacing the remote file if it exists.
    ///
    /// # Errors
    ///
    /// Returns `sftp-closed` for a closed or unknown session, `invalid-path` for an empty path, `not-found` for a
    /// missing local file or remote folder, `permission-denied`, and `sftp-failed` for a file over 64 MiB or a
    /// transfer that does not complete.
    pub async fn sftp_upload(
        &self,
        sftp_id: &str,
        local_path: &str,
        remote_path: &str,
    ) -> Result<(), CoreError> {
        self.sftp.upload(sftp_id, local_path, remote_path).await
    }

    /// Creates a remote folder.
    ///
    /// # Errors
    ///
    /// Returns `sftp-closed` for a closed or unknown session, `path-exists` when the path is taken, `not-found` for a
    /// missing parent, and `permission-denied`.
    pub async fn sftp_mkdir(&self, sftp_id: &str, path: &str) -> Result<(), CoreError> {
        self.sftp.mkdir(sftp_id, path).await
    }

    /// Removes a remote file, or a remote folder when `is_dir` is true. A folder must be empty.
    ///
    /// # Errors
    ///
    /// Returns `sftp-closed` for a closed or unknown session, `not-found` for a missing path, `permission-denied`,
    /// and `sftp-failed` for a folder that is not empty.
    pub async fn sftp_remove(
        &self,
        sftp_id: &str,
        path: &str,
        is_dir: bool,
    ) -> Result<(), CoreError> {
        self.sftp.remove(sftp_id, path, is_dir).await
    }

    /// Renames or moves a remote path. An existing path at the target is never replaced.
    ///
    /// # Errors
    ///
    /// Returns `sftp-closed` for a closed or unknown session, `not-found` when the source is missing, `path-exists`
    /// when the target exists, and `permission-denied`.
    pub async fn sftp_rename(
        &self,
        sftp_id: &str,
        from_path: &str,
        to_path: &str,
    ) -> Result<(), CoreError> {
        self.sftp.rename(sftp_id, from_path, to_path).await
    }

    /// Closes an SFTP session and its connection. The id is `sftp-closed` from then on.
    ///
    /// # Errors
    ///
    /// Returns `sftp-closed` for a closed or unknown session.
    pub async fn sftp_close(&self, sftp_id: &str) -> Result<(), CoreError> {
        self.sftp.close(sftp_id).await
    }

    /// The verifier for one login to `host`. With `trust_host_key`, it trusts the fingerprint from the last
    /// unknown-key failure of that host, and the failure is consumed here, so one confirmation covers one attempt.
    fn verifier_for(&self, host: Uuid, trust_host_key: bool) -> Arc<ConnectVerifier> {
        let confirmed = if trust_host_key {
            locked(&self.pending_trust).remove(&host)
        } else {
            None
        };
        Arc::new(ConnectVerifier::new(
            Arc::clone(&self.known_hosts),
            confirmed,
        ))
    }

    /// Keeps the fingerprint of an unknown key, so a confirmed retry can trust it.
    fn remember_fingerprint(&self, host: Uuid, fingerprint: &str) {
        locked(&self.pending_trust).insert(host, fingerprint.to_owned());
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
    use std::path::Path;

    use betterm_secret::SecretString;

    use super::*;
    use crate::host::HostAuth;
    use crate::ssh_import::tests::{Scratch, plain_key};

    /// A port where nothing listens, so the connect is refused at once.
    const CLOSED_PORT: u16 = 1;

    /// Compile-time check that a future is `Send`.
    fn assert_send<T: Send>(_future: &T) {}

    /// The text of a temporary path. The tests only build UTF-8 paths.
    fn as_text(path: &Path) -> &str {
        path.to_str().expect("a temporary path is UTF-8")
    }

    fn input_for(port: u16) -> HostInput {
        HostInput {
            name: "unit".to_owned(),
            group: None,
            hostname: "127.0.0.1".to_owned(),
            port,
            username: "unit-user".to_owned(),
            tags: vec![],
            auth: Some(HostAuth::Password(SecretString::new(
                "unit-password".to_owned(),
            ))),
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
    fn add_host_with_a_null_secret_is_invalid_input() {
        let betterm = Betterm::new();
        let mut input = input_for(22);
        input.auth = None;
        let error = betterm.add_host(input).expect_err("add needs a secret");
        assert_eq!(error.code(), ErrorCode::InvalidInput);
        assert!(betterm.list_hosts().is_empty());
    }

    #[test]
    fn update_host_replaces_the_fields_and_keeps_the_stored_secret() {
        let betterm = Betterm::new();
        let view = betterm.add_host(input_for(22)).expect("valid input");
        let mut input = input_for(2022);
        input.name = "renamed".to_owned();
        input.auth = None;
        let updated = betterm
            .update_host(&view.id, input)
            .expect("the host exists");
        assert_eq!(updated.id, view.id);
        assert_eq!(updated.name, "renamed");
        assert_eq!(updated.port, 2022);
        assert_eq!(betterm.list_hosts(), vec![updated]);
    }

    #[test]
    fn update_host_with_an_unknown_or_malformed_id_is_not_found() {
        let betterm = Betterm::new();
        for id in ["not-a-uuid", &Uuid::nil().to_string()] {
            let error = betterm
                .update_host(id, input_for(22))
                .expect_err("nothing has that id");
            assert_eq!(error.code(), ErrorCode::NotFound);
            assert_eq!(error.detail(), None);
        }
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

    #[tokio::test]
    async fn sftp_calls_on_an_unknown_session_are_sftp_closed() {
        let betterm = Betterm::new();
        for id in ["not-a-uuid", &Uuid::nil().to_string()] {
            let home = betterm.sftp_home(id).await.expect_err("no session");
            assert_eq!(home.code(), ErrorCode::SftpClosed);
            let list = betterm.sftp_list(id, "/").await.expect_err("no session");
            assert_eq!(list.code(), ErrorCode::SftpClosed);
            let close = betterm.sftp_close(id).await.expect_err("no session");
            assert_eq!(close.code(), ErrorCode::SftpClosed);
            assert_eq!(close.detail(), None);
        }
    }

    #[tokio::test]
    async fn sftp_open_for_an_unknown_host_is_not_found_and_opens_nothing() {
        let betterm = Betterm::new();
        let error = betterm
            .sftp_open(&Uuid::nil().to_string(), false)
            .await
            .expect_err("no such host");
        assert_eq!(error.code(), ErrorCode::NotFound);
        assert_eq!(error.detail(), None);
    }

    #[tokio::test]
    async fn sftp_open_to_a_refused_port_is_unreachable() {
        let betterm = Betterm::new();
        let view = betterm
            .add_host(input_for(CLOSED_PORT))
            .expect("valid input");
        let error = betterm
            .sftp_open(&view.id, false)
            .await
            .expect_err("nothing listens on the port");
        assert_eq!(error.code(), ErrorCode::Unreachable);
        assert_eq!(error.detail(), None);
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
        let betterm = Betterm::new();
        assert_send(&betterm.connect("id", false, 80, 24));
        assert_send(&betterm.session_write("id", "aGk="));
        assert_send(&betterm.session_resize("id", 80, 24));
        assert_send(&betterm.session_close("id"));
        assert_send(&betterm.sftp_open("id", false));
        assert_send(&betterm.sftp_home("id"));
        assert_send(&betterm.sftp_list("id", "/"));
        assert_send(&betterm.sftp_download("id", "/a", "/b"));
        assert_send(&betterm.sftp_upload("id", "/a", "/b"));
        assert_send(&betterm.sftp_mkdir("id", "/a"));
        assert_send(&betterm.sftp_remove("id", "/a", false));
        assert_send(&betterm.sftp_rename("id", "/a", "/b"));
        assert_send(&betterm.sftp_close("id"));
    }

    #[test]
    fn a_session_entry_whose_shell_ended_is_session_closed() {
        let sessions: Sessions = Arc::new(Mutex::new(HashMap::new()));
        let session = Uuid::now_v7();
        locked(&sessions).insert(session, SessionEntry { shell: None });
        let error = live_shell(&sessions, session).expect_err("the shell ended");
        assert_eq!(error.code(), ErrorCode::SessionClosed);
    }

    #[test]
    fn an_import_adds_the_concrete_hosts_of_a_config_file_and_skips_a_second_time() {
        let scratch = Scratch::new("facade-import");
        let key = scratch.write("keys/plain", &plain_key());
        let config = scratch.write(
            "config",
            &format!(
                "Host *\n  User everyone\nHost one\n  HostName one.example.test\n  Port 2200\n  IdentityFile {k}\nHost two\n  IdentityFile {k}\nHost locked\n  IdentityFile {missing}\n",
                k = key.display(),
                missing = scratch.path().join("keys/none").display(),
            ),
        );
        let betterm = Betterm::new();

        let first = betterm
            .import_ssh_config(Some(as_text(&config)))
            .expect("the config reads");
        let names: Vec<&str> = first
            .imported
            .iter()
            .map(|host| host.name.as_str())
            .collect();
        assert_eq!(names, ["one", "two"]);
        assert_eq!(first.imported[0].hostname, "one.example.test");
        assert_eq!(first.imported[0].port, 2200);
        assert_eq!(first.imported[1].hostname, "two");
        assert_eq!(first.imported[1].port, 22);
        assert_eq!(first.imported[0].auth_kind, crate::AuthKind::Key);
        assert_eq!(first.skipped.len(), 1);
        assert_eq!(first.skipped[0].alias, "locked");
        assert_eq!(first.skipped[0].reason.as_str(), "key-unreadable");
        assert_eq!(betterm.list_hosts().len(), 2);

        // A second import finds both hosts stored under their name and host name, so it adds neither again.
        let second = betterm
            .import_ssh_config(Some(as_text(&config)))
            .expect("the config reads again");
        assert!(second.imported.is_empty());
        assert_eq!(
            second.skipped.len(),
            1,
            "the unreadable key is still listed"
        );
        assert_eq!(betterm.list_hosts().len(), 2);
    }

    #[test]
    fn an_import_of_a_missing_file_is_not_found_and_of_a_bad_port_adds_nothing() {
        let scratch = Scratch::new("facade-bad");
        let betterm = Betterm::new();
        let missing = scratch.path().join("absent");
        let error = betterm
            .import_ssh_config(Some(as_text(&missing)))
            .expect_err("no such file");
        assert_eq!(error.code(), ErrorCode::NotFound);

        let bad = scratch.write("bad", "Host a\n  Port 0\n");
        let error = betterm
            .import_ssh_config(Some(as_text(&bad)))
            .expect_err("a zero port is refused");
        assert_eq!(error.code(), ErrorCode::InvalidInput);
        assert!(betterm.list_hosts().is_empty());
    }

    #[test]
    fn an_import_of_an_empty_path_is_invalid_input() {
        let error = Betterm::new()
            .import_ssh_config(Some(""))
            .expect_err("an empty path is refused");
        assert_eq!(error.code(), ErrorCode::InvalidInput);
    }
}
