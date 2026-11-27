//! Session events and the forwarder that turns betterm-ssh events into the contract's events.

use core::fmt;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use betterm_ssh::{CloseReason, SessionEvent as ShellEvent, ShellSession};
use serde::Serialize;
use tokio::sync::mpsc;
use uuid::Uuid;

use crate::error::{CoreError, ErrorCode};

/// The state of a session. It serializes as `"connecting"`, `"connected"`, `"closed"` or `"error"`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SessionState {
    /// The connection and authentication are in progress.
    Connecting,
    /// The shell is open.
    Connected,
    /// The session ended: by request, or because the remote shell exited.
    Closed,
    /// The session failed. The event carries the code.
    Error,
}

/// An event for the UI. It serializes as the contract's session-event payload, with camelCase keys and a `kind`
/// tag.
#[derive(Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum SessionEventView {
    /// Terminal output, base64 encoded.
    #[serde(rename_all = "camelCase")]
    Output {
        /// The session the output belongs to.
        session_id: String,
        /// The output bytes, base64 encoded.
        data_b64: String,
    },
    /// A state change.
    #[serde(rename_all = "camelCase")]
    State {
        /// The session whose state changed.
        session_id: String,
        /// The new state.
        state: SessionState,
        /// The error code for `error`, otherwise `None`.
        code: Option<ErrorCode>,
    },
}

impl fmt::Debug for SessionEventView {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Terminal output can hold typed secrets, so only its length is printed.
        match self {
            Self::Output {
                session_id,
                data_b64,
            } => f
                .debug_struct("Output")
                .field("session_id", session_id)
                .field("data_len", &data_b64.len())
                .finish(),
            Self::State {
                session_id,
                state,
                code,
            } => f
                .debug_struct("State")
                .field("session_id", session_id)
                .field("state", state)
                .field("code", code)
                .finish(),
        }
    }
}

/// Builds a state event.
pub(crate) fn state_event(
    session_id: &str,
    state: SessionState,
    code: Option<ErrorCode>,
) -> SessionEventView {
    SessionEventView::State {
        session_id: session_id.to_owned(),
        state,
        code,
    }
}

/// One open session. `shell` is `None` once the remote end has closed it, so later writes fail with
/// `session-closed` until the session is removed.
#[derive(Debug)]
pub(crate) struct SessionEntry {
    pub(crate) shell: Option<ShellSession>,
}

/// The open sessions, shared with the forwarder tasks.
pub(crate) type Sessions = Arc<Mutex<HashMap<Uuid, SessionEntry>>>;

/// Locks a table. A poisoned lock is recovered, because each table holds plain data that a panic cannot leave
/// half-written.
pub(crate) fn locked<T>(table: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    table.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Marks a session's shell as ended. The entry stays until the UI closes the session.
fn mark_ended(sessions: &Sessions, session: Uuid) {
    if let Some(entry) = locked(sessions).get_mut(&session) {
        entry.shell = None;
    }
}

/// Forwards one shell's events to the UI until the shell ends.
///
/// Output is re-encoded as base64 and sent in order. A `Closed` event becomes a state event, and it ends the
/// forwarder. If the UI stops receiving, the forwarder returns, which drops the shell's event receiver, and
/// betterm-ssh closes the shell.
pub(crate) async fn forward(
    session: Uuid,
    session_id: String,
    mut shell_events: mpsc::Receiver<ShellEvent>,
    out: mpsc::Sender<SessionEventView>,
    sessions: Sessions,
) {
    while let Some(event) = shell_events.recv().await {
        match event {
            ShellEvent::Output(bytes) => {
                let view = SessionEventView::Output {
                    session_id: session_id.clone(),
                    data_b64: STANDARD.encode(bytes),
                };
                if out.send(view).await.is_err() {
                    return;
                }
            }
            ShellEvent::Closed(reason) => {
                mark_ended(&sessions, session);
                let (state, code) = match reason {
                    CloseReason::Exited { .. } | CloseReason::Requested => {
                        (SessionState::Closed, None)
                    }
                    CloseReason::Failed(error) => {
                        (SessionState::Error, Some(CoreError::from(error).code()))
                    }
                };
                let _ = out.send(state_event(&session_id, state, code)).await;
                return;
            }
        }
    }
    // betterm-ssh always sends `Closed` last. The stream ending without it still ends the session.
    mark_ended(&sessions, session);
    let _ = out
        .send(state_event(&session_id, SessionState::Closed, None))
        .await;
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn an_output_event_serializes_with_the_contract_keys() {
        let event = SessionEventView::Output {
            session_id: "s-1".to_owned(),
            data_b64: "aGk=".to_owned(),
        };
        assert_eq!(
            serde_json::to_value(&event).expect("serializes"),
            json!({ "kind": "output", "sessionId": "s-1", "dataB64": "aGk=" })
        );
    }

    #[test]
    fn a_state_event_serializes_with_a_null_or_string_code() {
        let connected = state_event("s-1", SessionState::Connected, None);
        assert_eq!(
            serde_json::to_value(&connected).expect("serializes"),
            json!({ "kind": "state", "sessionId": "s-1", "state": "connected", "code": null })
        );
        let failed = state_event("s-1", SessionState::Error, Some(ErrorCode::Unreachable));
        assert_eq!(
            serde_json::to_value(&failed).expect("serializes"),
            json!({ "kind": "state", "sessionId": "s-1", "state": "error", "code": "unreachable" })
        );
    }

    #[test]
    fn every_state_serializes_as_its_contract_string() {
        for (state, text) in [
            (SessionState::Connecting, "connecting"),
            (SessionState::Connected, "connected"),
            (SessionState::Closed, "closed"),
            (SessionState::Error, "error"),
        ] {
            assert_eq!(
                serde_json::to_value(state).expect("serializes"),
                json!(text)
            );
        }
    }

    #[test]
    fn debug_of_output_shows_the_length_and_no_bytes() {
        let event = SessionEventView::Output {
            session_id: "s-1".to_owned(),
            data_b64: STANDARD.encode(b"typed-secret-text"),
        };
        let rendered = format!("{event:?}");
        assert!(rendered.contains("data_len"));
        assert!(!rendered.contains("typed"));
        assert!(!rendered.contains(&STANDARD.encode(b"typed-secret-text")));
    }

    #[tokio::test]
    async fn a_forwarder_for_a_stream_that_ends_early_reports_closed() {
        let session = Uuid::now_v7();
        let sessions: Sessions = Arc::new(Mutex::new(HashMap::new()));
        let (shell_tx, shell_rx) = mpsc::channel::<ShellEvent>(4);
        let (out_tx, mut out_rx) = mpsc::channel(4);
        drop(shell_tx);
        forward(
            session,
            session.to_string(),
            shell_rx,
            out_tx,
            Arc::clone(&sessions),
        )
        .await;
        let event = out_rx.recv().await.expect("a closed state is sent");
        assert_eq!(
            event,
            state_event(&session.to_string(), SessionState::Closed, None)
        );
    }
}
