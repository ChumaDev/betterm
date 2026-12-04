//! The IPC commands of the contract that the shell registers, grouped by area: the vault, the hosts, the
//! sessions, SFTP, the Known hosts, the sync folder, and the forks. Each one is a thin wrapper: it calls [`betterm_core::Betterm`]
//! and returns its result, which Tauri serializes to JSON. Argument names are snake_case here and camelCase in
//! JavaScript, which is how Tauri maps them.
//!
//! `create_vault`, `unlock_vault` and `restore_vault` take a password, and the core takes it as a `SecretString`. The
//! shell uses the one that betterm-core re-exports, so it depends on betterm-core only (ADR 0001).
//!
//! The commands hold no secrets and log nothing. Their arguments can carry a password, a key, a host name or a path,
//! so they are passed on and never printed.
//!
//! The file pickers are not in this module. The webview opens them with the dialog plugin, which the capabilities
//! file allows for open and save only.

mod activity;
mod forks;
mod hosts;
mod known;
mod sessions;
mod sftp;
mod sync;
mod vault_cmds;

use tauri::{Runtime, ipc::Invoke};

#[cfg(test)]
mod tests;

/// The handler that registers every command of the contract. `main` and the tests both use it, so there is one list.
pub fn handler<R: Runtime>() -> impl Fn(Invoke<R>) -> bool + Send + Sync + 'static {
    tauri::generate_handler![
        vault_cmds::vault_status,
        vault_cmds::lock_vault,
        vault_cmds::create_vault,
        vault_cmds::unlock_vault,
        vault_cmds::restore_vault,
        hosts::list_hosts,
        hosts::add_host,
        hosts::update_host,
        hosts::remove_host,
        hosts::import_ssh_config,
        hosts::stage_quick_connect,
        hosts::discard_quick_connect,
        sessions::connect,
        sessions::session_write,
        sessions::session_resize,
        sessions::session_close,
        sftp::sftp_open,
        sftp::sftp_home,
        sftp::sftp_list,
        sftp::sftp_download,
        sftp::sftp_upload,
        sftp::sftp_mkdir,
        sftp::sftp_remove,
        sftp::sftp_rename,
        sftp::sftp_close,
        known::list_known_hosts,
        known::reset_known_host,
        known::remove_known_host,
        sync::get_sync_folder,
        sync::get_sync_status,
        sync::set_sync_folder,
        sync::sync_now,
        sync::join_from_sync_folder,
        sync::restore_from_sync_folder,
        forks::list_forks,
        forks::fork_review,
        forks::resolve_fork,
        activity::report_activity
    ]
}
