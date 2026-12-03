//! Header selection by key epoch and parent links (ADR 0011, D3).
//!
//! A header names its parents by `HeaderId`, and it names every leaf its writer had seen when it committed (rule C).
//! This module decides which header a device uses from the headers it can see. It reads the header id, the writer,
//! the parent list and the key epoch. It never reads a revision number (CLAUDE.md rule 12).
//!
//! The rule, as the protocol model checks it (`models/protocol`):
//! 1. A header is usable when it is visible and every header it names is usable, along the whole chain. A header
//!    whose ancestor is missing waits.
//! 2. A leaf is a usable header that no usable header names.
//! 3. The selected header is the leaf at the highest key epoch, and between leaves of that epoch the one whose writer
//!    identifier sorts higher. Identifiers compare as their 16 bytes, first byte first.
//!
//! Two leaves of one writer break rule C, so they are an error here, not a tie to guess at.

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::file::names::WriterId;

/// The identity of one header write: 16 random bytes, generated per write (ADR 0011, D10).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct HeaderId(pub [u8; 16]);

/// What selection needs to know about one visible header.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeaderMeta {
    /// The header's identity.
    pub id: HeaderId,
    /// The device that wrote the header.
    pub writer: WriterId,
    /// The headers this one names as parents: every leaf its writer had seen when it committed. Empty for genesis.
    pub parents: Vec<HeaderId>,
    /// The key epoch the header was written under.
    pub key_epoch: u32,
}

/// The outcome of selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Selection {
    /// The header the device uses.
    Selected(HeaderId),
    /// No header is usable. The device uses none until a header arrives.
    None,
}

/// Why selection refused the visible headers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum SelectError {
    /// Two visible headers have the same id. Ids are random per write, so this is a malformed set.
    #[error("two headers share an id")]
    DuplicateId,
    /// Two leaves have the same writer. Rule C makes this impossible for a correct writer.
    #[error("two leaves are headers of one writer")]
    TwoLeavesOfOneWriter,
}

/// Selects the header a device uses from the headers it can see (ADR 0011, D3).
///
/// The result does not depend on the order of `headers`.
///
/// # Errors
///
/// Returns [`SelectError::DuplicateId`] when two entries share an id, and
/// [`SelectError::TwoLeavesOfOneWriter`] when two leaves have the same writer.
pub fn select_header(headers: &[HeaderMeta]) -> Result<Selection, SelectError> {
    let index = index_by_id(headers)?;
    let usable = usable_headers(headers, &index);
    let leaves = leaves(headers, &index, &usable);

    if has_repeated_writer(headers, &leaves) {
        return Err(SelectError::TwoLeavesOfOneWriter);
    }

    let top = leaves
        .iter()
        .enumerate()
        .filter(|&(_, &leaf)| leaf)
        .map(|(i, _)| headers[i].key_epoch)
        .max();
    let Some(top) = top else {
        return Ok(Selection::None);
    };
    let selected = leaves
        .iter()
        .enumerate()
        .filter(|&(i, &leaf)| leaf && headers[i].key_epoch == top)
        .max_by_key(|&(i, _)| headers[i].writer)
        .map(|(i, _)| headers[i].id);
    Ok(selected.map_or(Selection::None, Selection::Selected))
}

/// The leaves of the usable headers, sorted. A new header names these as its parents, so it closes every fork it saw
/// (ADR 0011, D3 rule 1 and rule C).
///
/// # Errors
///
/// Returns [`SelectError::DuplicateId`] when two entries share an id.
pub fn leaf_ids(headers: &[HeaderMeta]) -> Result<Vec<HeaderId>, SelectError> {
    let index = index_by_id(headers)?;
    let usable = usable_headers(headers, &index);
    let leaves = leaves(headers, &index, &usable);
    let mut ids: Vec<HeaderId> = leaves
        .iter()
        .enumerate()
        .filter(|&(_, &leaf)| leaf)
        .map(|(i, _)| headers[i].id)
        .collect();
    ids.sort();
    Ok(ids)
}

/// Maps each header id to its position, and refuses a repeated id.
fn index_by_id(
    headers: &[HeaderMeta],
) -> Result<std::collections::HashMap<HeaderId, usize>, SelectError> {
    let mut index = std::collections::HashMap::with_capacity(headers.len());
    for (i, header) in headers.iter().enumerate() {
        if index.insert(header.id, i).is_some() {
            return Err(SelectError::DuplicateId);
        }
    }
    Ok(index)
}

/// The usable headers: visible, and every parent usable. Computed to a fixed point, so the order of the input does
/// not matter, and a header that names itself, directly or through a cycle, never becomes usable.
fn usable_headers(
    headers: &[HeaderMeta],
    index: &std::collections::HashMap<HeaderId, usize>,
) -> Vec<bool> {
    let mut usable = vec![false; headers.len()];
    loop {
        let mut changed = false;
        for (i, header) in headers.iter().enumerate() {
            if usable[i] {
                continue;
            }
            let all_parents_usable = header
                .parents
                .iter()
                .all(|parent| index.get(parent).is_some_and(|&k| usable[k]));
            if all_parents_usable {
                usable[i] = true;
                changed = true;
            }
        }
        if !changed {
            return usable;
        }
    }
}

/// The leaves: usable headers that no usable header names as a parent.
fn leaves(
    headers: &[HeaderMeta],
    index: &std::collections::HashMap<HeaderId, usize>,
    usable: &[bool],
) -> Vec<bool> {
    let mut named = vec![false; headers.len()];
    for (i, header) in headers.iter().enumerate() {
        if !usable[i] {
            continue;
        }
        for parent in &header.parents {
            if let Some(&k) = index.get(parent) {
                named[k] = true;
            }
        }
    }
    usable
        .iter()
        .zip(&named)
        .map(|(&usable, &named)| usable && !named)
        .collect()
}

/// Whether one writer owns two leaves.
fn has_repeated_writer(headers: &[HeaderMeta], leaves: &[bool]) -> bool {
    let mut seen = std::collections::BTreeSet::new();
    leaves
        .iter()
        .enumerate()
        .any(|(i, &leaf)| leaf && !seen.insert(headers[i].writer))
}

#[cfg(test)]
mod tests;
