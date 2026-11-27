//! Forwards betterm-core's session events to the webview under the contract's event name.

use betterm_core::Betterm;
use tauri::{AppHandle, Emitter, Runtime};

/// The event name of the IPC contract. Its payload is `betterm_core::SessionEventView`, which serializes as the
/// contract's session-event payload.
pub const SESSION_EVENT: &str = "betterm://session-event";

/// Starts the task that forwards session events to the webview. It takes the receiver from `core`, so it can run
/// once for a given `Betterm`.
///
/// The task drains the receiver for the life of the app. If the webview cannot take an event, the event is dropped
/// and the loop keeps going, so the session readers in betterm-ssh never stall on a full channel.
///
/// # Errors
///
/// Returns an error when the receiver was already taken.
pub fn spawn_session_forwarder<R: Runtime>(
    app: &AppHandle<R>,
    core: &Betterm,
) -> Result<(), &'static str> {
    let mut events = core
        .event_receiver()
        .ok_or("the session event receiver was already taken")?;
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        while let Some(event) = events.recv().await {
            let _ = app.emit(SESSION_EVENT, event);
        }
    });
    Ok(())
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use std::sync::mpsc;
    use std::time::Duration;

    use serde_json::{Value, json};
    use tauri::test::{mock_builder, mock_context, noop_assets};
    use tauri::{Listener, Manager};

    use super::*;

    /// A connect to a port where nothing listens fails at once, and it emits `connecting` then `error`.
    #[test]
    fn a_failed_connect_reaches_the_webview_under_the_contract_event_name() {
        let scratch = crate::test_support::Scratch::new("events");
        let core = Betterm::with_vault_path(scratch.path().join("betterm.vault"));
        core.create_vault(betterm_core::SecretString::new(
            "correct horse battery".to_owned(),
        ))
        .expect("the test vault is created");
        let app = mock_builder()
            .manage(scratch)
            .manage(core)
            .build(mock_context(noop_assets()))
            .expect("the test app builds");
        let (sender, received) = mpsc::channel::<Value>();
        app.listen(SESSION_EVENT, move |event| {
            let payload: Value = serde_json::from_str(event.payload()).expect("a JSON payload");
            let _ = sender.send(payload);
        });

        let core = app.state::<Betterm>();
        spawn_session_forwarder(app.handle(), core.inner()).expect("the receiver is free");
        assert!(spawn_session_forwarder(app.handle(), core.inner()).is_err());

        let host = core
            .add_host(
                serde_json::from_value(json!({
                    "name": "unit",
                    "group": null,
                    "hostname": "127.0.0.1",
                    "port": 1,
                    "username": "unit-user",
                    "tags": [],
                    "auth": { "kind": "password", "password": "unit-password" }
                }))
                .expect("a valid host input"),
            )
            .expect("stored");
        let refused = tauri::async_runtime::block_on(core.connect(&host.id, false, 80, 24));
        assert!(refused.is_err());

        let wait = Duration::from_secs(10);
        let connecting = received
            .recv_timeout(wait)
            .expect("connecting is forwarded");
        assert_eq!(connecting["kind"], json!("state"));
        assert_eq!(connecting["state"], json!("connecting"));
        assert_eq!(connecting["code"], Value::Null);
        let session_id = connecting["sessionId"]
            .as_str()
            .expect("a session id")
            .to_owned();

        let failed = received
            .recv_timeout(wait)
            .expect("the failure is forwarded");
        assert_eq!(failed["kind"], json!("state"));
        assert_eq!(failed["sessionId"], json!(session_id));
        assert_eq!(failed["state"], json!("error"));
        assert_eq!(failed["code"], json!("unreachable"));
    }
}
