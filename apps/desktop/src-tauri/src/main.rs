//! The Betterm desktop shell (Tauri 2). It holds one betterm-core `Betterm` in managed state, registers the IPC
//! commands of the contract, and forwards session events to the webview. It holds no business logic.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod autolock;
mod commands;
mod events;
mod sync_loop;
mod sync_view;
#[cfg(test)]
mod test_support;

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use betterm_core::Betterm;
use tauri::{App, Manager, Runtime};

/// The vault file, in the app data directory (ADR 0006: the folder vault file of M1).
const VAULT_FILE_NAME: &str = "betterm.vault";

fn main() -> tauri::Result<()> {
    tauri::Builder::default()
        // File pickers for the webview. The webview may call only the open and save commands of this plugin (see
        // capabilities/default.json).
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let core = open_core(app);
            events::spawn_session_forwarder(app.handle(), &core)?;
            app.manage(core);
            app.manage(sync_loop::SyncLoop::new());
            autolock::spawn(app.handle().clone());
            Ok(())
        })
        .invoke_handler(commands::handler())
        .build(tauri::generate_context!())?
        .run(|_app, _event| {});
    Ok(())
}

/// The Betterm of the app, with its vault file in the app data directory. The directory is created when it is
/// missing. If it cannot be resolved or created, the app starts with no vault file: the vault commands then report
/// `vault-absent`, and `create_vault` reports `vault-io`. The path is never logged, so the error is not kept.
fn open_core<R: Runtime>(app: &App<R>) -> Betterm {
    let vault_file = app
        .path()
        .app_data_dir()
        .ok()
        .and_then(|dir| vault_file_in(&dir).ok());
    match vault_file {
        Some(path) => Betterm::with_vault_path(path),
        None => Betterm::new(),
    }
}

/// The vault file in `dir`, after `dir` is created. Only the folder is created; the file is not.
fn vault_file_in(dir: &Path) -> io::Result<PathBuf> {
    fs::create_dir_all(dir)?;
    Ok(dir.join(VAULT_FILE_NAME))
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::vault_file_in;
    use crate::test_support::Scratch;

    #[test]
    fn the_vault_folder_is_created_and_the_file_is_not() {
        let scratch = Scratch::new("folder");
        let dir = scratch.path().join("app-data");
        assert!(!dir.exists());

        let path = vault_file_in(&dir).expect("the folder is created");
        assert!(dir.is_dir());
        assert_eq!(path, dir.join("betterm.vault"));
        assert!(!path.exists(), "only the folder is created, not the vault");
    }

    #[test]
    fn an_existing_vault_file_is_not_touched() {
        let scratch = Scratch::new("existing");
        let path = vault_file_in(scratch.path()).expect("the folder exists");
        std::fs::write(&path, b"kept").expect("a file is written");
        assert_eq!(vault_file_in(scratch.path()).expect("still there"), path);
        assert_eq!(std::fs::read(&path).expect("read back"), b"kept");
    }
}
