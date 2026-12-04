//! What a device shows for an item, which the checks compare between devices. Test code only.

use std::collections::BTreeMap;

use betterm_sync::RecordId;

use crate::vault::tests::summary;
use crate::vault::*;
use crate::{Body, Item};

/// What a device shows for one item: nothing live, one host, or the heads of a fork with their bodies. A body is its
/// `summary`, and `None` is a deletion. The bodies hold test data, so the type derives no `Debug`.
#[derive(PartialEq, Eq)]
pub(super) enum View {
    Removed,
    Live(String),
    Forked(Vec<(RecordId, Option<String>)>),
}

/// The view of every item of a device, by item id bytes.
pub(super) fn views(vault: &Vault) -> Result<BTreeMap<[u8; 16], View>, VaultError> {
    let mut out = BTreeMap::new();
    for entry in &vault.entries {
        let view = if entry.forked {
            let mut heads: Vec<(RecordId, Option<String>)> = vault
                .fork_heads(entry.item_id)?
                .into_iter()
                .map(|head| (head.record_id, body_text(&head.body)))
                .collect();
            heads.sort_by_key(|(record, _)| record.0);
            View::Forked(heads)
        } else if entry.live {
            View::Live(summary(&vault.get_host(entry.item_id)?))
        } else {
            View::Removed
        };
        out.insert(entry.item_id.0, view);
    }
    Ok(out)
}

/// The text of a body for comparisons: the host summary, or `None` for a deletion.
pub(super) fn body_text(body: &Body) -> Option<String> {
    match body {
        Body::Item(Item::Host(host)) => Some(summary(host)),
        Body::Item(_) => Some(String::from("not a host")),
        Body::Tombstone => None,
    }
}
