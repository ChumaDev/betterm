//! The session commands of the facade: connect, write, resize and close, and the events they emit.

use std::sync::Arc;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use betterm_secret::SecretBytes;
use betterm_ssh::{ConnectOptions, SshConnection, SshError};
use uuid::Uuid;

use crate::error::{CoreError, ErrorCode};
use crate::host;
use crate::known_hosts::ConnectVerifier;
use crate::session::{
    SessionEntry, SessionEventView, SessionState, Sessions, forward, locked, state_event,
};

use super::hosts::key_of;
use super::{Betterm, parse_id};

impl Betterm {
    /// Connects to a host and opens its shell. It returns the session id.
    ///
    /// With `trust_host_key` false, an unknown host key fails with `host-key-unknown`, whose detail is the
    /// fingerprint. The UI asks the user to confirm it and calls again with `trust_host_key` true. That call stores
    /// the key in the vault only when it has the fingerprint the failure named. A changed key is `host-key-changed`,
    /// a hard block.
    ///
    /// Session events for this connect can arrive before the returned id reaches the UI. The UI should hold an
    /// event whose session id it does not know yet.
    ///
    /// # Errors
    ///
    /// Returns `vault-locked` or `vault-absent` when the vault is not open, `not-found` for an unknown host,
    /// `invalid-input` for a zero size, and the code for the failure otherwise.
    pub async fn connect(
        &self,
        host_id: &str,
        trust_host_key: bool,
        cols: u32,
        rows: u32,
    ) -> Result<String, CoreError> {
        let (host, options) = self.login(host_id, Some((cols, rows)))?;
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

    /// The id and the login options of a stored host. The vault gate comes first, so a locked vault is
    /// `vault-locked`. A `size` must be non-zero when it is given. A key login loads its key record here, and the
    /// options then hold the key until the caller has connected with them.
    pub(super) fn login(
        &self,
        host_id: &str,
        size: Option<(u32, u32)>,
    ) -> Result<(Uuid, ConnectOptions), CoreError> {
        self.vault.with_open(|vault| {
            let host = parse_id(host_id)?;
            if size.is_some_and(|(cols, rows)| cols == 0 || rows == 0) {
                return Err(CoreError::of(ErrorCode::InvalidInput));
            }
            let stored = vault.get_host(host::item_id(host))?;
            let key = match key_of(&stored.auth) {
                Some(key_id) => vault.get_ssh_key(key_id)?,
                None => None,
            };
            Ok((host, host::login_options(stored, key)?))
        })
    }

    /// The verifier for one login to `host`. With `trust_host_key`, it trusts the fingerprint from the last
    /// unknown-key failure of that host, and the failure is consumed here, so one confirmation covers one attempt.
    pub(super) fn verifier_for(&self, host: Uuid, trust_host_key: bool) -> Arc<ConnectVerifier> {
        let confirmed = if trust_host_key {
            locked(&self.pending_trust).remove(&host)
        } else {
            None
        };
        Arc::new(ConnectVerifier::new(Arc::clone(&self.vault), confirmed))
    }

    /// Keeps the fingerprint of an unknown key, so a confirmed retry can trust it.
    pub(super) fn remember_fingerprint(&self, host: Uuid, fingerprint: &str) {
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

/// The shell of a session that is still open. The lock is released before the caller awaits.
pub(super) fn live_shell(
    sessions: &Sessions,
    session: Uuid,
) -> Result<betterm_ssh::ShellSession, CoreError> {
    let table = locked(sessions);
    match table.get(&session) {
        None => Err(CoreError::of(ErrorCode::NotFound)),
        Some(SessionEntry { shell: None }) => Err(CoreError::of(ErrorCode::SessionClosed)),
        Some(SessionEntry { shell: Some(shell) }) => Ok(shell.clone()),
    }
}
