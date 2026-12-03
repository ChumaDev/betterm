//! The views the shell sends to the webview about sync: the counts of one pass, and the status of an automatic pass. They
//! hold counts and an error code, never a path, a record or a key.

use betterm_core::{CoreError, FolderSyncPass};

/// The result of one sync pass, as the sync screen shows it.
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncPassView {
    /// Records this device sent to the folder.
    pub records_pushed: usize,
    /// Records this device accepted from the folder.
    pub records_pulled: usize,
    /// Records refused: they do not verify, or a file under their name conflicts with them.
    pub records_refused: usize,
    /// Records that wait for a parent which has not arrived yet.
    pub records_pending: usize,
    /// Whether the folder holds a header that this vault can use.
    pub header_selected: bool,
}

impl SyncPassView {
    /// The view of a pass: its counts, and whether the folder holds a usable header.
    #[must_use]
    pub fn of(pass: &FolderSyncPass) -> Self {
        Self {
            records_pushed: pass.records.pushed,
            records_pulled: pass.records.pulled,
            records_refused: pass.records.refused.len(),
            records_pending: pass.records.pending.len(),
            header_selected: pass.header.selected.is_some(),
        }
    }
}

/// The status of one automatic pass. A pass that succeeded sets `pass`; a pass that failed sets `error`.
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncStatusView {
    /// The result of the pass, when it succeeded.
    pub pass: Option<SyncPassView>,
    /// The error of the pass, when it failed. The webview maps its code to a message.
    pub error: Option<CoreError>,
}

impl SyncStatusView {
    /// The status of a pass outcome.
    #[must_use]
    pub fn of(outcome: &Result<FolderSyncPass, CoreError>) -> Self {
        match outcome {
            Ok(pass) => Self {
                pass: Some(SyncPassView::of(pass)),
                error: None,
            },
            Err(error) => Self {
                pass: None,
                error: Some(error.clone()),
            },
        }
    }
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use betterm_core::{Betterm, SecretString};
    use serde_json::json;

    use super::*;
    use crate::test_support::Scratch;

    #[test]
    fn a_failed_pass_serializes_its_error_code_and_no_pass() {
        let scratch = Scratch::new("status-view");
        let core = Betterm::with_vault_path(scratch.path().join("betterm.vault"));
        core.create_vault(SecretString::new("correct horse battery".to_owned()))
            .expect("the test vault is created");
        // No sync folder is set, so a pass is unreachable. This is the answer the command tests check for `sync_now`.
        let outcome = tauri::async_runtime::block_on(core.sync_now());
        let view = SyncStatusView::of(&outcome);
        assert_eq!(
            serde_json::to_value(view).ok(),
            Some(json!({ "pass": null, "error": { "code": "unreachable", "detail": null } }))
        );
    }
}
