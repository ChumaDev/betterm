//! The activity report that restarts the auto-lock count (docs/DESIGN.md section 5.15). The webview sends it on user
//! input, at most every few seconds. It carries no data.

use betterm_core::Betterm;
use tauri::State;

/// Records that the user was active, so the vault is not auto-locked for another full limit.
#[tauri::command]
pub fn report_activity(core: State<'_, Betterm>) {
    core.report_activity();
}
