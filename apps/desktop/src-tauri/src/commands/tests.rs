#![allow(clippy::unwrap_used, clippy::expect_used)]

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
use crate::sync_loop::SyncLoop;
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
        .manage(SyncLoop::detached())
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

    let added = call(&window, "add_host", json!({ "input": password_host(1) })).expect("stored");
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
fn quick_connect_targets_are_staged_in_memory_and_discarded_by_id() {
    let (_app, window) = test_window();
    let mut target = password_host(1);
    target["tags"] = json!([]);
    let staged = call(&window, "stage_quick_connect", json!({ "input": target })).expect("staged");
    assert_eq!(
        keys_of(&staged),
        [
            "authKind", "group", "hostname", "id", "name", "port", "tags", "username"
        ]
    );
    assert!(!staged.to_string().contains("unit-password"));
    // A staged target is not a saved host.
    assert_eq!(call(&window, "list_hosts", json!({})), Ok(json!([])));

    let target_id = staged["id"].as_str().expect("an id").to_owned();
    assert_eq!(
        call(
            &window,
            "discard_quick_connect",
            json!({ "hostId": target_id })
        ),
        Ok(Value::Null)
    );
    // A target with tags is refused, because a staged target is not in the host list.
    assert_eq!(
        call(
            &window,
            "stage_quick_connect",
            json!({ "input": password_host(1) })
        ),
        Err(json!({ "code": "invalid-input", "detail": null }))
    );
}

#[test]
fn list_hosts_on_a_locked_vault_is_an_error_not_an_empty_list() {
    let (_app, window) = test_window();
    assert_eq!(call(&window, "lock_vault", json!({})), Ok(Value::Null));
    assert_eq!(
        call(&window, "list_hosts", json!({})),
        Err(json!({ "code": "vault-locked", "detail": null }))
    );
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

    let added = call(&window, "add_host", json!({ "input": password_host(1) })).expect("stored");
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
    let added = call(window, "add_host", json!({ "input": password_host(port) })).expect("stored");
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

#[test]
fn known_host_commands_use_the_contract_names_and_arguments() {
    let (_app, window) = test_window();
    assert_eq!(call(&window, "list_known_hosts", json!({})), Ok(json!([])));
    assert_eq!(
        call(
            &window,
            "reset_known_host",
            json!({ "knownId": NO_SUCH_ID })
        ),
        Err(json!({ "code": "not-found", "detail": null }))
    );
    assert_eq!(
        call(
            &window,
            "remove_known_host",
            json!({ "knownId": NO_SUCH_ID })
        ),
        Err(json!({ "code": "not-found", "detail": null }))
    );
}

#[test]
fn sync_commands_use_the_contract_names_and_arguments() {
    // ADR 0011, D13: the sync folder is local state. Without one a pass is unreachable, and once one is set it is kept.
    let (_app, window) = test_window();
    assert_eq!(call(&window, "get_sync_folder", json!({})), Ok(Value::Null));
    // No automatic pass has run in this app, so there is no status yet.
    assert_eq!(call(&window, "get_sync_status", json!({})), Ok(Value::Null));
    assert_eq!(
        call(&window, "sync_now", json!({})),
        Err(json!({ "code": "unreachable", "detail": null }))
    );
    assert_eq!(
        call(
            &window,
            "set_sync_folder",
            json!({ "path": "/shared/betterm" })
        ),
        Ok(Value::Null)
    );
    assert_eq!(
        call(&window, "get_sync_folder", json!({})),
        Ok(json!("/shared/betterm"))
    );
    assert!(is_argument_error(&call(
        &window,
        "set_sync_folder",
        json!({})
    )));
    // The recovery code is checked before the folder is read, so a wrong code is refused even though the folder set above
    // does not exist on this machine.
    assert_eq!(
        call(
            &window,
            "restore_from_sync_folder",
            json!({ "recoveryCode": "ABCD", "newPassword": "a new password" })
        ),
        Err(json!({ "code": "recovery-invalid", "detail": null }))
    );
}

#[test]
fn fork_commands_use_the_contract_names_and_arguments() {
    // A new vault has no forks, so the list is empty. An unknown item is not found, for review and for a choice.
    let (_app, window) = test_window();
    assert_eq!(call(&window, "list_forks", json!({})), Ok(json!([])));
    assert_eq!(
        call(&window, "fork_review", json!({ "itemId": NO_SUCH_ID })),
        Err(json!({ "code": "not-found", "detail": null }))
    );
    assert_eq!(
        call(
            &window,
            "resolve_fork",
            json!({ "itemId": NO_SUCH_ID, "seenHeads": [], "chosenHead": NO_SUCH_ID })
        ),
        Err(json!({ "code": "not-found", "detail": null }))
    );
    // A missing argument is refused by Tauri before the core is called.
    assert!(is_argument_error(&call(&window, "fork_review", json!({}))));
    assert!(is_argument_error(&call(
        &window,
        "resolve_fork",
        json!({ "itemId": NO_SUCH_ID, "seenHeads": [] })
    )));
}

#[test]
fn a_host_with_one_version_is_not_a_fork() {
    // The review and the choice both refuse an item with no fork as invalid input, and nothing is written.
    let (_app, window) = test_window();
    let host_id = stored_host_id(&window, 1);
    assert_eq!(call(&window, "list_forks", json!({})), Ok(json!([])));
    assert_eq!(
        call(&window, "fork_review", json!({ "itemId": host_id })),
        Err(json!({ "code": "invalid-input", "detail": null }))
    );
    assert_eq!(
        call(&window, "list_hosts", json!({}))
            .expect("listed")
            .as_array()
            .map(Vec::len),
        Some(1)
    );
}

#[test]
fn a_head_id_that_is_not_a_uuid_is_not_found() {
    let (_app, window) = test_window();
    let host_id = stored_host_id(&window, 1);
    assert_eq!(
        call(
            &window,
            "resolve_fork",
            json!({ "itemId": host_id, "seenHeads": ["not-a-uuid"], "chosenHead": "not-a-uuid" })
        ),
        Err(json!({ "code": "not-found", "detail": null }))
    );
    assert_eq!(
        call(&window, "fork_review", json!({ "itemId": "not-a-uuid" })),
        Err(json!({ "code": "not-found", "detail": null }))
    );
}

#[test]
fn fork_commands_on_a_locked_or_absent_vault_say_so() {
    let (_app, window) = test_window();
    assert_eq!(call(&window, "lock_vault", json!({})), Ok(Value::Null));
    let locked = json!({ "code": "vault-locked", "detail": null });
    assert_eq!(call(&window, "list_forks", json!({})), Err(locked.clone()));
    assert_eq!(
        call(&window, "fork_review", json!({ "itemId": NO_SUCH_ID })),
        Err(locked.clone())
    );
    assert_eq!(
        call(
            &window,
            "resolve_fork",
            json!({ "itemId": NO_SUCH_ID, "seenHeads": [], "chosenHead": NO_SUCH_ID })
        ),
        Err(locked)
    );

    let (_app, absent) = test_window_with(Betterm::new());
    assert_eq!(
        call(&absent, "list_forks", json!({})),
        Err(json!({ "code": "vault-absent", "detail": null }))
    );
}
