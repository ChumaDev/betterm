//! The session commands: connect, write, resize and close a shell.

use betterm_core::{Betterm, CoreError};
use tauri::State;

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
