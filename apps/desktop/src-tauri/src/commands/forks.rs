//! The fork commands (ADR 0007): list the forked items, review the heads of one, and choose the head that closes its
//! fork. Each one calls the facade and returns its result. A review holds no secret value (see betterm-core).

use betterm_core::{Betterm, CoreError, ForkReview, ForkSummary};
use tauri::State;

/// Lists the forked items, each with its kind. Nothing is decrypted. Fails with `vault-locked` while the vault is locked.
#[tauri::command]
pub fn list_forks(core: State<'_, Betterm>) -> Result<Vec<ForkSummary>, CoreError> {
    core.list_forks()
}

/// Returns the heads of a forked item for the user to compare. Secret fields are named, with no value.
#[tauri::command]
pub fn fork_review(core: State<'_, Betterm>, item_id: String) -> Result<ForkReview, CoreError> {
    core.fork_review(&item_id)
}

/// Closes the fork of an item with the head the user chose. `seen_heads` are the head ids the review showed. When they
/// are not the heads the item has now, nothing is written and the answer is `fork-changed`.
#[tauri::command]
pub fn resolve_fork(
    core: State<'_, Betterm>,
    item_id: String,
    seen_heads: Vec<String>,
    chosen_head: String,
) -> Result<(), CoreError> {
    core.resolve_fork(&item_id, &seen_heads, &chosen_head)
}
