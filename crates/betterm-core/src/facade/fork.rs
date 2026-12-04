//! The fork commands of the facade: list the forked items, review the heads of one, and choose a head (ADR 0007).
//! The host list still fails for a fork, as it did before (`hosts.rs`). These commands are how the UI reaches a fork.

use betterm_sync::RecordId;
use betterm_vault::{ItemId, Vault, VaultError};
use uuid::Uuid;

use crate::error::CoreError;
use crate::fork::{ForkKind, ForkReview, ForkSummary, head_view};
use crate::host;

use super::{Betterm, parse_id};

impl Betterm {
    /// Lists the forked items, each with its kind, in item id order. Nothing is decrypted.
    ///
    /// # Errors
    ///
    /// Returns `vault-locked` or `vault-absent` when the vault is not open.
    pub fn list_forks(&self) -> Result<Vec<ForkSummary>, CoreError> {
        self.vault.with_open(|vault| {
            Ok(vault
                .forked_items()
                .into_iter()
                .map(|forked| ForkSummary {
                    item_id: Uuid::from_bytes(forked.item_id.0).to_string(),
                    kind: ForkKind::from(forked.item_type),
                })
                .collect())
        })
    }

    /// Returns the heads of a forked item for the user to compare. Each head has its fields that are not secret, and
    /// the names of its secret fields with no values. No secret value is in the review (see the `fork` module).
    ///
    /// # Errors
    ///
    /// Returns `vault-locked` or `vault-absent` when the vault is not open, `not-found` for an unknown item or an id
    /// that is not a UUID, and `invalid-input` for an item with no fork.
    pub fn fork_review(&self, item_id: &str) -> Result<ForkReview, CoreError> {
        self.vault.with_open(|vault| {
            let item = host::item_id(parse_id(item_id)?);
            let heads = vault.fork_heads(item)?;
            Ok(ForkReview {
                kind: fork_kind(vault, item)?,
                heads: heads.iter().map(head_view).collect(),
            })
        })
    }

    /// Closes the fork of `item_id` with the body of `chosen_head`. `seen_heads` are the head ids that
    /// [`Betterm::fork_review`] returned. When they are not the heads the item has now, the choice is refused with
    /// `fork-changed`, and the UI shows the heads again. Nothing is written on any error.
    ///
    /// # Errors
    ///
    /// Returns `vault-locked` or `vault-absent` when the vault is not open, `not-found` for an unknown item or a head id
    /// that is not a UUID, `fork-changed` for heads that changed, `invalid-input` for an item with no fork or a chosen
    /// head that was not among `seen_heads`, and `vault-io` or `vault-integrity` when the write fails.
    pub fn resolve_fork(
        &self,
        item_id: &str,
        seen_heads: &[String],
        chosen_head: &str,
    ) -> Result<(), CoreError> {
        self.vault.with_open(|vault| {
            let item = host::item_id(parse_id(item_id)?);
            let seen = seen_heads
                .iter()
                .map(|head| record_id(head))
                .collect::<Result<Vec<RecordId>, CoreError>>()?;
            vault.resolve_fork(item, &seen, record_id(chosen_head)?)?;
            Ok(())
        })
    }
}

/// The kind of a forked item. The heads are read first, so an item that is not forked has already failed.
fn fork_kind(vault: &Vault, item: ItemId) -> Result<ForkKind, CoreError> {
    vault
        .forked_items()
        .into_iter()
        .find(|forked| forked.item_id == item)
        .map(|forked| ForkKind::from(forked.item_type))
        .ok_or_else(|| CoreError::from(VaultError::NotForked))
}

/// The record id of a head, from its UUID string. Anything that is not a UUID names no head.
fn record_id(text: &str) -> Result<RecordId, CoreError> {
    Ok(RecordId(parse_id(text)?.into_bytes()))
}
