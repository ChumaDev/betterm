//! The Betterm desktop shell (Tauri 2). It holds one betterm-core `Betterm` in managed state, registers the IPC
//! commands of the contract, and forwards session events to the webview. It holds no business logic.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod events;

use betterm_core::Betterm;
use tauri::Manager;

fn main() -> tauri::Result<()> {
    tauri::Builder::default()
        .manage(Betterm::new())
        // File pickers for the webview. The webview may call only the open and save commands of this plugin (see
        // capabilities/default.json).
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let core = app.state::<Betterm>();
            events::spawn_session_forwarder(app.handle(), core.inner())?;
            Ok(())
        })
        .invoke_handler(commands::handler())
        .build(tauri::generate_context!())?
        .run(|_app, _event| {});
    Ok(())
}
