//! The fork review as the UI reads it: the kind of a forked item, and each of its heads with its fields. Every type here
//! serializes as the contract's camelCase keys. Their `Debug` lists ids and counts only, so no host name reaches a log.

use core::fmt;

use betterm_vault::{Body, ForkHead, ItemType};
use serde::Serialize;
use uuid::Uuid;

use super::fields::fields_of;

/// The kind of a forked item. It serializes as a kebab-case string.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ForkKind {
    Group,
    Host,
    Identity,
    SshKey,
    Snippet,
    KnownHost,
    PortForward,
    Setting,
}

impl From<ItemType> for ForkKind {
    fn from(item_type: ItemType) -> Self {
        match item_type {
            ItemType::Group => Self::Group,
            ItemType::Host => Self::Host,
            ItemType::Identity => Self::Identity,
            ItemType::SshKey => Self::SshKey,
            ItemType::Snippet => Self::Snippet,
            ItemType::KnownHost => Self::KnownHost,
            ItemType::PortForward => Self::PortForward,
            ItemType::Setting => Self::Setting,
        }
    }
}

/// A forked item in the list of forks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForkSummary {
    /// The item id, as a UUID string.
    pub item_id: String,
    /// The kind of the item.
    pub kind: ForkKind,
}

/// A forked item with each of its heads. The heads are in head id order.
#[derive(Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForkReview {
    /// The kind of the item.
    pub kind: ForkKind,
    /// Each head of the item: one version of it.
    pub heads: Vec<ForkHeadView>,
}

impl fmt::Debug for ForkReview {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ForkReview")
            .field("kind", &self.kind)
            .field("heads", &self.heads.len())
            .finish()
    }
}

/// One head of a forked item. Its secret fields are named in `secret_fields`, and no value of them is in this view.
#[derive(Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForkHeadView {
    /// The record of this head, as a UUID string. The UI passes it back to `resolve_fork`.
    pub head_id: String,
    /// True when this head is a deletion. A deletion has no fields.
    pub deleted: bool,
    /// The fields that are not secret, as name and value pairs.
    pub fields: Vec<FieldView>,
    /// The names of the secret fields this head holds. Their values stay in the core.
    pub secret_fields: Vec<String>,
}

impl fmt::Debug for ForkHeadView {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ForkHeadView")
            .field("head_id", &self.head_id)
            .field("deleted", &self.deleted)
            .finish_non_exhaustive()
    }
}

/// One field that is not secret: its name, and its value as text.
#[derive(Clone, PartialEq, Eq, Serialize)]
pub struct FieldView {
    pub name: String,
    pub value: String,
}

impl fmt::Debug for FieldView {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // The name only: the value can be a host name (CLAUDE.md rule 5).
        f.debug_struct("FieldView")
            .field("name", &self.name)
            .finish_non_exhaustive()
    }
}

/// The view of one head. A tombstone is a deletion with no fields.
pub(crate) fn head_view(head: &ForkHead) -> ForkHeadView {
    let head_id = Uuid::from_bytes(head.record_id.0).to_string();
    match &head.body {
        Body::Tombstone => ForkHeadView {
            head_id,
            deleted: true,
            fields: Vec::new(),
            secret_fields: Vec::new(),
        },
        Body::Item(item) => {
            let fields = fields_of(item);
            ForkHeadView {
                head_id,
                deleted: false,
                fields: fields.plain,
                secret_fields: fields.secret.into_iter().map(str::to_owned).collect(),
            }
        }
    }
}
