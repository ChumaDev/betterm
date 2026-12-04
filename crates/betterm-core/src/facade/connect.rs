//! The connect command of the facade, and the events it emits. The commands that act on an open session are in
//! session_io.rs.

use std::sync::Arc;

use betterm_ssh::{SshConnection, SshError};
use uuid::Uuid;

use crate::error::{CoreError, ErrorCode};
use crate::session::{SessionEntry, SessionEventView, SessionState, forward, locked, state_event};

use super::{Betterm, parse_id};

impl Betterm {
    /// Connects to a host and opens its shell. It returns the session id.
    ///
    /// With `trust_host_key` false, an unknown host key fails with `host-key-unknown`, whose detail is the
    /// fingerprint. The UI asks the user to confirm it and calls again with `trust_host_key` true. That call stores
    /// the key in the vault only when it has the fingerprint the failure named. A changed key is `host-key-changed`,
    /// a hard block.
    ///
    /// A discard of a staged Quick connect target, or a lock, cancels the attempt while it is connecting. The attempt
    /// then returns `not-found` for a discard and `vault-locked` for a lock, and it drops the password it holds before
    /// the password is handed to the SSH layer. A password already handed over is not recalled, and the SSH layer may
    /// still write it.
    ///
    /// Session events for this connect can arrive before the returned id reaches the UI. The UI should hold an
    /// event whose session id it does not know yet.
    ///
    /// # Errors
    ///
    /// Returns `vault-locked` or `vault-absent` when the vault is not open, `not-found` for an unknown host or a
    /// discarded target, `invalid-input` for a zero size, and the code for the failure otherwise.
    pub async fn connect(
        &self,
        host_id: &str,
        trust_host_key: bool,
        cols: u32,
        rows: u32,
    ) -> Result<String, CoreError> {
        let (host, options, staged) = match self.login(host_id, Some((cols, rows))) {
            Ok(login) => login,
            Err(error) => {
                // A staged target that fails before it connects (a zero size) ends its attempt too.
                if let Ok(id) = parse_id(host_id) {
                    self.forget_quick(id);
                }
                return Err(error);
            }
        };
        // The attempt registers after the login has read the host. The check sees a discard or a lock that ran before
        // the registration, and the registration gets any that runs after it.
        let mut attempt = self.attempts.begin(host, staged);
        if let Err(code) = self.may_go_on(host, staged) {
            return Err(CoreError::of(code));
        }
        let verifier = self.verifier_for(host, staged, trust_host_key);

        let session = Uuid::now_v7();
        let session_id = session.to_string();
        self.emit(state_event(&session_id, SessionState::Connecting, None))
            .await;

        let connection = match attempt.run(SshConnection::connect(options, verifier)).await {
            Err(code) => return Err(self.cancelled(&session_id, code).await),
            Ok(Ok(connection)) => connection,
            Ok(Err(error)) => {
                // An unknown key keeps a staged Quick connect target for the retry that the user confirms. A target that a
                // discard forgot during the handshake keeps nothing, and the attempt ends as not-found. Any other failure
                // ends the attempt, so the target goes too.
                if let SshError::HostKeyUnknown { fingerprint } = &error {
                    if !self.remember_fingerprint(host, staged, fingerprint) {
                        return Err(self.cancelled(&session_id, ErrorCode::NotFound).await);
                    }
                } else {
                    self.forget_quick(host);
                }
                return Err(self.fail(&session_id, error).await);
            }
        };

        let (shell, shell_events) = match attempt.run(connection.open_shell(cols, rows)).await {
            Err(code) => return Err(self.cancelled(&session_id, code).await),
            Ok(Ok(opened)) => opened,
            Ok(Err(error)) => {
                self.forget_quick(host);
                return Err(self.fail(&session_id, error).await);
            }
        };
        // The connection is open, so a staged Quick connect target has done its job. Forgetting it also cancels any other
        // attempt to the same target that is still connecting.
        self.forget_quick(host);
        // The check and the insert share the session table lock, so a lock that drains the table either sees this
        // session or refuses it (ADR 0011, ruling 3A).
        let refused = {
            let mut table = locked(&self.sessions);
            if self.vault_is_open() {
                table.insert(session, SessionEntry { shell: Some(shell) });
                None
            } else {
                Some(shell)
            }
        };
        if let Some(refused) = refused {
            tokio::spawn(async move {
                let _ = refused.close().await;
            });
            self.emit(state_event(
                &session_id,
                SessionState::Error,
                Some(ErrorCode::VaultLocked),
            ))
            .await;
            return Err(CoreError::of(ErrorCode::VaultLocked));
        }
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

    /// Reports an attempt that a discard or a lock cancelled, and returns its error.
    async fn cancelled(&self, session_id: &str, code: ErrorCode) -> CoreError {
        self.emit(state_event(session_id, SessionState::Error, Some(code)))
            .await;
        CoreError::of(code)
    }
}
