//! The SFTP commands: open, list, transfer, change and close a session.

use betterm_core::{Betterm, CoreError, SftpEntryView};
use tauri::State;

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
