//! The seven IPC commands of the contract. Each one is a thin wrapper: it calls [`Betterm`] and returns its result,
//! which Tauri serializes to JSON. Argument names are snake_case here and camelCase in JavaScript, which is how
//! Tauri maps them.
//!
//! The commands hold no secrets and log nothing. Their arguments can carry a password or a key, so they are
//! passed on and never printed.

use betterm_core::{Betterm, CoreError, HostInput, HostView};
use tauri::{Runtime, State, ipc::Invoke};

/// Lists the stored hosts.
#[tauri::command]
pub fn list_hosts(core: State<'_, Betterm>) -> Vec<HostView> {
    core.list_hosts()
}

/// Stores a host and returns its view.
#[tauri::command]
pub fn add_host(core: State<'_, Betterm>, input: HostInput) -> Result<HostView, CoreError> {
    core.add_host(input)
}

/// Removes a host and its secrets.
#[tauri::command]
pub fn remove_host(core: State<'_, Betterm>, host_id: String) -> Result<(), CoreError> {
    core.remove_host(&host_id)
}

/// Connects to a host and opens its shell. It returns the session id.
#[tauri::command]
pub async fn connect(
    core: State<'_, Betterm>,
    host_id: String,
    trust_host_key: bool,
    cols: u32,
    rows: u32,
) -> Result<String, CoreError> {
    core.connect(&host_id, trust_host_key, cols, rows).await
}

/// Writes input to a session. `data_b64` is the base64 of the bytes.
#[tauri::command]
pub async fn session_write(
    core: State<'_, Betterm>,
    session_id: String,
    data_b64: String,
) -> Result<(), CoreError> {
    core.session_write(&session_id, &data_b64).await
}

/// Resizes a session's terminal.
#[tauri::command]
pub async fn session_resize(
    core: State<'_, Betterm>,
    session_id: String,
    cols: u32,
    rows: u32,
) -> Result<(), CoreError> {
    core.session_resize(&session_id, cols, rows).await
}

/// Closes a session.
#[tauri::command]
pub async fn session_close(core: State<'_, Betterm>, session_id: String) -> Result<(), CoreError> {
    core.session_close(&session_id).await
}

/// The handler that registers the seven commands. `main` and the tests both use it, so there is one list.
pub fn handler<R: Runtime>() -> impl Fn(Invoke<R>) -> bool + Send + Sync + 'static {
    tauri::generate_handler![
        list_hosts,
        add_host,
        remove_host,
        connect,
        session_write,
        session_resize,
        session_close
    ]
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use betterm_core::Betterm;
    use serde_json::{Value, json};
    use tauri::ipc::{CallbackFn, InvokeBody};
    use tauri::test::{
        INVOKE_KEY, MockRuntime, get_ipc_response, mock_builder, mock_context, noop_assets,
    };
    use tauri::webview::InvokeRequest;
    use tauri::{WebviewWindow, WebviewWindowBuilder};

    use super::handler;

    /// A nil UUID names no host or session, so it is `not-found`.
    const NO_SUCH_ID: &str = "00000000-0000-0000-0000-000000000000";

    /// A test app with the real handler, a managed `Betterm`, and one window to send IPC calls to.
    fn test_window() -> (tauri::App<MockRuntime>, WebviewWindow<MockRuntime>) {
        let app = mock_builder()
            .manage(Betterm::new())
            .invoke_handler(handler())
            .build(mock_context(noop_assets()))
            .expect("the test app builds");
        let window = WebviewWindowBuilder::new(&app, "main", Default::default())
            .build()
            .expect("the test window opens");
        (app, window)
    }

    /// An IPC request as the webview sends it, with the arguments as a JSON object.
    fn request(command: &str, arguments: Value) -> InvokeRequest {
        InvokeRequest {
            cmd: command.into(),
            callback: CallbackFn(0),
            error: CallbackFn(1),
            url: if cfg!(any(windows, target_os = "android")) {
                "http://tauri.localhost"
            } else {
                "tauri://localhost"
            }
            .parse()
            .expect("a valid URL"),
            body: InvokeBody::Json(arguments),
            headers: Default::default(),
            invoke_key: INVOKE_KEY.to_string(),
        }
    }

    /// Runs a command over IPC. `Ok` is its JSON result, `Err` is the JSON error.
    fn call(
        window: &WebviewWindow<MockRuntime>,
        command: &str,
        arguments: Value,
    ) -> Result<Value, Value> {
        get_ipc_response(window, request(command, arguments))
            .map(|body| body.deserialize::<Value>().expect("the result is JSON"))
    }

    /// A password host that refuses connections, so a connect fails at once without a network.
    fn password_host(port: u16) -> Value {
        json!({
            "name": "unit",
            "group": null,
            "hostname": "127.0.0.1",
            "port": port,
            "username": "unit-user",
            "tags": ["unit"],
            "auth": { "kind": "password", "password": "unit-password" }
        })
    }

    fn keys_of(value: &Value) -> Vec<String> {
        let mut keys: Vec<String> = value
            .as_object()
            .expect("an object")
            .keys()
            .cloned()
            .collect();
        keys.sort();
        keys
    }

    #[test]
    fn host_commands_use_the_contract_names_and_camel_case_shapes() {
        let (_app, window) = test_window();
        assert_eq!(call(&window, "list_hosts", json!({})), Ok(json!([])));

        let added =
            call(&window, "add_host", json!({ "input": password_host(1) })).expect("stored");
        assert_eq!(
            keys_of(&added),
            [
                "authKind", "group", "hostname", "id", "name", "port", "tags", "username"
            ]
        );
        assert_eq!(added["authKind"], json!("password"));
        assert_eq!(added["group"], Value::Null);
        assert_eq!(added["port"], json!(1));
        // The view never carries the secret.
        assert!(!added.to_string().contains("unit-password"));

        let listed = call(&window, "list_hosts", json!({})).expect("listed");
        assert_eq!(listed, json!([added.clone()]));

        let host_id = added["id"].as_str().expect("an id").to_owned();
        assert_eq!(
            call(&window, "remove_host", json!({ "hostId": host_id })),
            Ok(Value::Null)
        );
        assert_eq!(call(&window, "list_hosts", json!({})), Ok(json!([])));
    }

    #[test]
    fn a_key_host_is_stored_with_the_key_kind() {
        let (_app, window) = test_window();
        let key_host = json!({
            "name": "key-unit",
            "group": "lab",
            "hostname": "127.0.0.1",
            "port": 2,
            "username": "unit-user",
            "tags": [],
            "auth": { "kind": "key", "keyPem": "not-a-real-key", "passphrase": null }
        });
        let added = call(&window, "add_host", json!({ "input": key_host })).expect("stored");
        assert_eq!(added["authKind"], json!("key"));
        assert_eq!(added["group"], json!("lab"));
        assert!(!added.to_string().contains("not-a-real-key"));
    }

    #[test]
    fn errors_reach_the_webview_as_code_and_detail() {
        let (_app, window) = test_window();
        let invalid = call(&window, "add_host", json!({ "input": password_host(0) }));
        assert_eq!(
            invalid,
            Err(json!({ "code": "invalid-input", "detail": null }))
        );

        let missing = call(&window, "remove_host", json!({ "hostId": NO_SUCH_ID }));
        assert_eq!(missing, Err(json!({ "code": "not-found", "detail": null })));
    }

    #[test]
    fn connect_takes_the_contract_arguments_and_reports_its_code() {
        let (_app, window) = test_window();
        let unknown = call(
            &window,
            "connect",
            json!({ "hostId": NO_SUCH_ID, "trustHostKey": false, "cols": 80, "rows": 24 }),
        );
        assert_eq!(unknown, Err(json!({ "code": "not-found", "detail": null })));

        let added =
            call(&window, "add_host", json!({ "input": password_host(1) })).expect("stored");
        let host_id = added["id"].as_str().expect("an id").to_owned();
        let refused = call(
            &window,
            "connect",
            json!({ "hostId": host_id, "trustHostKey": false, "cols": 80, "rows": 24 }),
        );
        assert_eq!(
            refused,
            Err(json!({ "code": "unreachable", "detail": null }))
        );
    }

    #[test]
    fn session_commands_on_an_unknown_session_are_not_found() {
        let (_app, window) = test_window();
        let not_found = json!({ "code": "not-found", "detail": null });
        assert_eq!(
            call(
                &window,
                "session_write",
                json!({ "sessionId": NO_SUCH_ID, "dataB64": "aGk=" })
            ),
            Err(not_found.clone())
        );
        assert_eq!(
            call(
                &window,
                "session_resize",
                json!({ "sessionId": NO_SUCH_ID, "cols": 80, "rows": 24 })
            ),
            Err(not_found.clone())
        );
        assert_eq!(
            call(&window, "session_close", json!({ "sessionId": NO_SUCH_ID })),
            Err(not_found)
        );
    }
}
