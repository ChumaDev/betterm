//! The IPC commands of the contract that the shell registers: `vault_status` and `lock_vault`, the seven session and
//! host commands, `update_host`, `import_ssh_config`, and the nine SFTP commands. Each one is a thin wrapper: it calls
//! [`Betterm`] and returns its result, which Tauri serializes to JSON. Argument names are snake_case here and camelCase
//! in JavaScript, which is how Tauri maps them.
//!
//! `create_vault`, `unlock_vault` and `restore_vault` take a password, and the core takes it as a `SecretString`. The
//! shell may depend on betterm-core only (ADR 0001), and betterm-core does not yet re-export that type, so those three
//! commands are not registered in this module.
//!
//! The commands hold no secrets and log nothing. Their arguments can carry a password, a key, a host name or a path,
//! so they are passed on and never printed.
//!
//! The file pickers are not in this module. The webview opens them with the dialog plugin, which the capabilities
//! file allows for open and save only.

use betterm_core::{
    Betterm, CoreError, HostInput, HostView, ImportResult, SftpEntryView, VaultStatus,
};
use tauri::{Runtime, State, ipc::Invoke};

/// Whether the vault is absent, locked, or unlocked. It answers `"absent"`, `"locked"` or `"unlocked"`.
#[tauri::command]
pub fn vault_status(core: State<'_, Betterm>) -> VaultStatus {
    core.vault_status()
}

/// Closes the vault and drops its keys. The open sessions stay open.
#[tauri::command]
pub fn lock_vault(core: State<'_, Betterm>) {
    core.lock_vault();
}

/// The recovery code shown once after a vault is created. The shell keeps no copy of it.
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecoveryCodeView {
    /// The code text, grouped in fours. Shown once; never logged or stored.
    pub code: String,
}

/// Creates the vault file with `password`, and leaves it unlocked. Returns the recovery code for the one display.
#[tauri::command]
pub fn create_vault(
    core: State<'_, Betterm>,
    password: String,
) -> Result<RecoveryCodeView, CoreError> {
    let code = core.create_vault(betterm_core::SecretString::new(password))?;
    Ok(RecoveryCodeView {
        code: code.expose_secret().to_owned(),
    })
}

/// Unlocks the vault with `password`.
#[tauri::command]
pub fn unlock_vault(core: State<'_, Betterm>, password: String) -> Result<(), CoreError> {
    core.unlock_vault(betterm_core::SecretString::new(password))
}

/// Restores access with the recovery code and sets a new password.
#[tauri::command]
pub fn restore_vault(
    core: State<'_, Betterm>,
    recovery_code: String,
    new_password: String,
) -> Result<(), CoreError> {
    core.restore_vault(
        betterm_core::SecretString::new(recovery_code),
        betterm_core::SecretString::new(new_password),
    )
}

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

/// Replaces the fields of a stored host and returns its view. A `null` secret in `input` keeps the stored one.
#[tauri::command]
pub fn update_host(
    core: State<'_, Betterm>,
    host_id: String,
    input: HostInput,
) -> Result<HostView, CoreError> {
    core.update_host(&host_id, input)
}

/// Imports the hosts of an OpenSSH config file. `path` is `null` for `.ssh/config` of the local user. The import
/// runs off the main thread, because it reads the config and its key files.
#[tauri::command]
pub async fn import_ssh_config(
    core: State<'_, Betterm>,
    path: Option<String>,
) -> Result<ImportResult, CoreError> {
    core.import_ssh_config(path.as_deref())
}

/// Opens an SFTP session to a host, with its own SSH connection, and returns the SFTP session id.
#[tauri::command]
pub async fn sftp_open(
    core: State<'_, Betterm>,
    host_id: String,
    trust_host_key: bool,
) -> Result<String, CoreError> {
    core.sftp_open(&host_id, trust_host_key).await
}

/// The login folder of an SFTP session.
#[tauri::command]
pub async fn sftp_home(core: State<'_, Betterm>, sftp_id: String) -> Result<String, CoreError> {
    core.sftp_home(&sftp_id).await
}

/// Lists the entries of a remote folder.
#[tauri::command]
pub async fn sftp_list(
    core: State<'_, Betterm>,
    sftp_id: String,
    path: String,
) -> Result<Vec<SftpEntryView>, CoreError> {
    core.sftp_list(&sftp_id, &path).await
}

/// Downloads a remote file to a local path.
#[tauri::command]
pub async fn sftp_download(
    core: State<'_, Betterm>,
    sftp_id: String,
    remote_path: String,
    local_path: String,
) -> Result<(), CoreError> {
    core.sftp_download(&sftp_id, &remote_path, &local_path)
        .await
}

/// Uploads a local file to a remote path.
#[tauri::command]
pub async fn sftp_upload(
    core: State<'_, Betterm>,
    sftp_id: String,
    local_path: String,
    remote_path: String,
) -> Result<(), CoreError> {
    core.sftp_upload(&sftp_id, &local_path, &remote_path).await
}

/// Creates a remote folder.
#[tauri::command]
pub async fn sftp_mkdir(
    core: State<'_, Betterm>,
    sftp_id: String,
    path: String,
) -> Result<(), CoreError> {
    core.sftp_mkdir(&sftp_id, &path).await
}

/// Removes a remote file, or a remote folder when `is_dir` is true.
#[tauri::command]
pub async fn sftp_remove(
    core: State<'_, Betterm>,
    sftp_id: String,
    path: String,
    is_dir: bool,
) -> Result<(), CoreError> {
    core.sftp_remove(&sftp_id, &path, is_dir).await
}

/// Renames or moves a remote path.
#[tauri::command]
pub async fn sftp_rename(
    core: State<'_, Betterm>,
    sftp_id: String,
    from_path: String,
    to_path: String,
) -> Result<(), CoreError> {
    core.sftp_rename(&sftp_id, &from_path, &to_path).await
}

/// Closes an SFTP session and its connection.
#[tauri::command]
pub async fn sftp_close(core: State<'_, Betterm>, sftp_id: String) -> Result<(), CoreError> {
    core.sftp_close(&sftp_id).await
}

/// The handler that registers every command of the contract. `main` and the tests both use it, so there is one list.
pub fn handler<R: Runtime>() -> impl Fn(Invoke<R>) -> bool + Send + Sync + 'static {
    tauri::generate_handler![
        vault_status,
        lock_vault,
        create_vault,
        unlock_vault,
        restore_vault,
        list_hosts,
        add_host,
        update_host,
        remove_host,
        import_ssh_config,
        connect,
        session_write,
        session_resize,
        session_close,
        sftp_open,
        sftp_home,
        sftp_list,
        sftp_download,
        sftp_upload,
        sftp_mkdir,
        sftp_remove,
        sftp_rename,
        sftp_close
    ]
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use std::fs;

    use betterm_core::Betterm;
    use serde_json::{Value, json};
    use tauri::ipc::{CallbackFn, InvokeBody};
    use tauri::test::{
        INVOKE_KEY, MockRuntime, get_ipc_response, mock_builder, mock_context, noop_assets,
    };
    use tauri::webview::InvokeRequest;
    use tauri::{WebviewWindow, WebviewWindowBuilder};

    use super::handler;
    use crate::test_support::Scratch;
    use tauri::Manager;

    /// A nil UUID names no host or session, so it is `not-found`.
    const NO_SUCH_ID: &str = "00000000-0000-0000-0000-000000000000";

    /// A test app with the real handler, a managed `Betterm`, and one window to send IPC calls to.
    fn test_window() -> (tauri::App<MockRuntime>, WebviewWindow<MockRuntime>) {
        let scratch = Scratch::new("window");
        let core = unlocked_core(&scratch);
        let (app, window) = test_window_with(core);
        let _ = app.manage(scratch);
        (app, window)
    }

    /// A Betterm whose vault is created and unlocked in `scratch`, so the host and SFTP commands can run.
    fn unlocked_core(scratch: &Scratch) -> Betterm {
        let core = Betterm::with_vault_path(scratch.path().join("betterm.vault"));
        core.create_vault(betterm_core::SecretString::new(
            "correct horse battery".to_owned(),
        ))
        .expect("the test vault is created");
        core
    }

    /// The same test app, with `core` as its managed `Betterm`.
    fn test_window_with(core: Betterm) -> (tauri::App<MockRuntime>, WebviewWindow<MockRuntime>) {
        let app = mock_builder()
            .manage(core)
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
    fn vault_status_and_lock_use_the_contract_names_and_answer_the_vault_state() {
        let scratch = Scratch::new("status");
        let vault_file = scratch.path().join("betterm.vault");
        let (_app, window) = test_window_with(Betterm::with_vault_path(vault_file.clone()));

        // No file at the path: the vault is absent. Nothing is open, so lock answers null and changes nothing.
        assert_eq!(
            call(&window, "vault_status", json!({})),
            Ok(json!("absent"))
        );
        assert_eq!(call(&window, "lock_vault", json!({})), Ok(Value::Null));
        assert_eq!(
            call(&window, "vault_status", json!({})),
            Ok(json!("absent"))
        );

        // A file at the path is a locked vault. Status does not open the file, so its content does not matter here.
        fs::write(&vault_file, b"not a vault").expect("a file is written");
        assert_eq!(
            call(&window, "vault_status", json!({})),
            Ok(json!("locked"))
        );
        assert_eq!(call(&window, "lock_vault", json!({})), Ok(Value::Null));
        assert_eq!(
            call(&window, "vault_status", json!({})),
            Ok(json!("locked"))
        );
    }

    #[test]
    fn a_shell_with_no_vault_path_reports_the_vault_as_absent() {
        let (_app, window) = test_window_with(Betterm::new());
        assert_eq!(
            call(&window, "vault_status", json!({})),
            Ok(json!("absent"))
        );
        assert_eq!(call(&window, "lock_vault", json!({})), Ok(Value::Null));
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

    /// The error of an SFTP call on a closed or unknown session.
    fn sftp_closed() -> Value {
        json!({ "code": "sftp-closed", "detail": null })
    }

    /// Tauri answers a call whose arguments do not match the command with a string. A `CoreError` is an object, so
    /// the two can be told apart.
    fn is_argument_error(outcome: &Result<Value, Value>) -> bool {
        matches!(outcome, Err(error) if error.is_string())
    }

    /// Adds a password host and returns its id.
    fn stored_host_id(window: &WebviewWindow<MockRuntime>, port: u16) -> String {
        let added =
            call(window, "add_host", json!({ "input": password_host(port) })).expect("stored");
        added["id"].as_str().expect("an id").to_owned()
    }

    #[test]
    fn add_host_refuses_a_null_secret_as_invalid_input() {
        let (_app, window) = test_window();
        let mut host = password_host(1);
        host["auth"] = Value::Null;
        assert_eq!(
            call(&window, "add_host", json!({ "input": host })),
            Err(json!({ "code": "invalid-input", "detail": null }))
        );
        assert_eq!(call(&window, "list_hosts", json!({})), Ok(json!([])));
    }

    #[test]
    fn update_host_maps_host_id_and_input_and_keeps_the_secret_on_null() {
        let (_app, window) = test_window();
        let host_id = stored_host_id(&window, 1);

        let mut renamed = password_host(1);
        renamed["name"] = json!("renamed");
        renamed["auth"] = Value::Null;
        let updated = call(
            &window,
            "update_host",
            json!({ "hostId": host_id, "input": renamed }),
        )
        .expect("updated");
        assert_eq!(updated["id"], json!(host_id));
        assert_eq!(updated["name"], json!("renamed"));
        assert_eq!(updated["authKind"], json!("password"));
        assert!(!updated.to_string().contains("unit-password"));

        assert_eq!(
            call(
                &window,
                "update_host",
                json!({ "hostId": NO_SUCH_ID, "input": password_host(1) })
            ),
            Err(json!({ "code": "not-found", "detail": null }))
        );
        let misnamed = call(
            &window,
            "update_host",
            json!({ "host_id": host_id, "input": password_host(1) }),
        );
        assert!(is_argument_error(&misnamed));
    }

    #[test]
    fn import_ssh_config_maps_the_path_and_null_for_the_default() {
        let (_app, window) = test_window();
        let empty = call(&window, "import_ssh_config", json!({ "path": "" }));
        assert_eq!(
            empty,
            Err(json!({ "code": "invalid-input", "detail": null }))
        );

        // A relative path that does not exist is `not-found`. It is not created anywhere by the test.
        let missing = call(
            &window,
            "import_ssh_config",
            json!({ "path": "betterm-unit-no-such-dir/config" }),
        );
        assert_eq!(missing, Err(json!({ "code": "not-found", "detail": null })));

        // `null` reads `.ssh/config` of the machine running the test, which may or may not exist. Either outcome
        // shows the argument arrived: an import result, or a contract error.
        match call(&window, "import_ssh_config", json!({ "path": null })) {
            Ok(result) => {
                assert!(result["imported"].is_array());
                assert!(result["skipped"].is_array());
            }
            Err(error) => assert!(error["code"].is_string()),
        }
    }

    #[test]
    fn sftp_open_maps_host_id_and_trust_host_key() {
        let (_app, window) = test_window();
        assert_eq!(
            call(
                &window,
                "sftp_open",
                json!({ "hostId": NO_SUCH_ID, "trustHostKey": false })
            ),
            Err(json!({ "code": "not-found", "detail": null }))
        );

        let host_id = stored_host_id(&window, 1);
        // A port where nothing listens fails at once, with the same code as connect.
        assert_eq!(
            call(
                &window,
                "sftp_open",
                json!({ "hostId": host_id, "trustHostKey": false })
            ),
            Err(json!({ "code": "unreachable", "detail": null }))
        );
        assert!(is_argument_error(&call(
            &window,
            "sftp_open",
            json!({ "host_id": host_id, "trustHostKey": false })
        )));
    }

    #[test]
    fn sftp_home_maps_sftp_id() {
        let (_app, window) = test_window();
        assert_eq!(
            call(&window, "sftp_home", json!({ "sftpId": NO_SUCH_ID })),
            Err(sftp_closed())
        );
        assert!(is_argument_error(&call(
            &window,
            "sftp_home",
            json!({ "sftp_id": NO_SUCH_ID })
        )));
    }

    #[test]
    fn sftp_list_maps_sftp_id_and_path() {
        let (_app, window) = test_window();
        assert_eq!(
            call(
                &window,
                "sftp_list",
                json!({ "sftpId": NO_SUCH_ID, "path": "/srv" })
            ),
            Err(sftp_closed())
        );
        assert!(is_argument_error(&call(
            &window,
            "sftp_list",
            json!({ "sftpId": NO_SUCH_ID })
        )));
    }

    #[test]
    fn sftp_download_maps_sftp_id_and_both_paths() {
        let (_app, window) = test_window();
        assert_eq!(
            call(
                &window,
                "sftp_download",
                json!({ "sftpId": NO_SUCH_ID, "remotePath": "/srv/a", "localPath": "/home/unit/a" })
            ),
            Err(sftp_closed())
        );
        assert!(is_argument_error(&call(
            &window,
            "sftp_download",
            json!({ "sftpId": NO_SUCH_ID, "remotePath": "/srv/a" })
        )));
    }

    #[test]
    fn sftp_upload_maps_sftp_id_and_both_paths() {
        let (_app, window) = test_window();
        assert_eq!(
            call(
                &window,
                "sftp_upload",
                json!({ "sftpId": NO_SUCH_ID, "localPath": "/home/unit/a", "remotePath": "/srv/a" })
            ),
            Err(sftp_closed())
        );
        assert!(is_argument_error(&call(
            &window,
            "sftp_upload",
            json!({ "sftpId": NO_SUCH_ID, "local_path": "/home/unit/a", "remotePath": "/srv/a" })
        )));
    }

    #[test]
    fn sftp_mkdir_maps_sftp_id_and_path() {
        let (_app, window) = test_window();
        assert_eq!(
            call(
                &window,
                "sftp_mkdir",
                json!({ "sftpId": NO_SUCH_ID, "path": "/srv/new" })
            ),
            Err(sftp_closed())
        );
        assert!(is_argument_error(&call(
            &window,
            "sftp_mkdir",
            json!({ "sftpId": NO_SUCH_ID })
        )));
    }

    #[test]
    fn sftp_remove_maps_sftp_id_path_and_is_dir() {
        let (_app, window) = test_window();
        assert_eq!(
            call(
                &window,
                "sftp_remove",
                json!({ "sftpId": NO_SUCH_ID, "path": "/srv/old", "isDir": true })
            ),
            Err(sftp_closed())
        );
        assert!(is_argument_error(&call(
            &window,
            "sftp_remove",
            json!({ "sftpId": NO_SUCH_ID, "path": "/srv/old" })
        )));
    }

    #[test]
    fn sftp_rename_maps_sftp_id_and_both_paths() {
        let (_app, window) = test_window();
        assert_eq!(
            call(
                &window,
                "sftp_rename",
                json!({ "sftpId": NO_SUCH_ID, "fromPath": "/srv/a", "toPath": "/srv/b" })
            ),
            Err(sftp_closed())
        );
        assert!(is_argument_error(&call(
            &window,
            "sftp_rename",
            json!({ "sftpId": NO_SUCH_ID, "from_path": "/srv/a", "toPath": "/srv/b" })
        )));
    }

    #[test]
    fn sftp_close_maps_sftp_id() {
        let (_app, window) = test_window();
        assert_eq!(
            call(&window, "sftp_close", json!({ "sftpId": NO_SUCH_ID })),
            Err(sftp_closed())
        );
        assert!(is_argument_error(&call(&window, "sftp_close", json!({}))));
    }
}
