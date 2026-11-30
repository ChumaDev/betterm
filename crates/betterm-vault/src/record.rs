//! Decrypted record content: the body and the payload that carries the item id and type (ARCHITECTURE section 7.2).

use betterm_sync::{RecordEnvelope, RecordId};

use crate::{
    Group, Host, Identity, ItemId, ItemType, KnownHost, PortForward, Setting, Snippet, SshKey,
    VaultError,
};

/// One item body. Each variant carries the item's content.
#[derive(Debug)]
pub enum Item {
    Group(Group),
    Host(Host),
    Identity(Identity),
    SshKey(SshKey),
    Snippet(Snippet),
    KnownHost(KnownHost),
    PortForward(PortForward),
    Setting(Setting),
}

impl Item {
    /// The id of the item this body belongs to.
    #[must_use]
    pub fn id(&self) -> ItemId {
        match self {
            Self::Group(v) => v.id,
            Self::Host(v) => v.id,
            Self::Identity(v) => v.id,
            Self::SshKey(v) => v.id,
            Self::Snippet(v) => v.id,
            Self::KnownHost(v) => v.id,
            Self::PortForward(v) => v.id,
            Self::Setting(v) => v.id,
        }
    }

    /// The item type of this body.
    #[must_use]
    pub fn item_type(&self) -> ItemType {
        match self {
            Self::Group(_) => ItemType::Group,
            Self::Host(_) => ItemType::Host,
            Self::Identity(_) => ItemType::Identity,
            Self::SshKey(_) => ItemType::SshKey,
            Self::Snippet(_) => ItemType::Snippet,
            Self::KnownHost(_) => ItemType::KnownHost,
            Self::PortForward(_) => ItemType::PortForward,
            Self::Setting(_) => ItemType::Setting,
        }
    }
}

/// The body of a record: an item, or a deletion.
#[derive(Debug)]
pub enum Body {
    Item(Item),
    /// A deletion. Tombstones are never removed in v0.1 (ADR 0007).
    Tombstone,
}

/// The decrypted payload of one record (ARCHITECTURE section 7.2).
///
/// The payload repeats `record_id`, `parents` and `revision`, which the envelope also holds. It
/// carries `item_id` and `item_type`, which the envelope does not hold.
#[derive(Debug)]
pub struct Payload {
    pub record_id: RecordId,
    pub item_id: ItemId,
    pub item_type: ItemType,
    pub parents: Vec<RecordId>,
    pub revision: u64,
    pub body: Body,
}

impl Payload {
    /// Checks the payload against the envelope after decryption (ARCHITECTURE section 7.2, steps 3 and 4).
    ///
    /// `record_id` and `parents` must equal the envelope fields. The revision copy is not checked: no decision reads a
    /// revision number (CLAUDE.md rule 12). An item body must
    /// belong to `item_id` and have `item_type`. Any mismatch is `VaultError::Integrity` for this record.
    ///
    /// # Errors
    ///
    /// Returns [`VaultError::Integrity`] on any mismatch.
    pub fn check_against(&self, envelope: &RecordEnvelope) -> Result<(), VaultError> {
        let fields_match = self.record_id == envelope.record_id && self.parents == envelope.parents;
        let body_matches = match &self.body {
            Body::Item(item) => item.id() == self.item_id && item.item_type() == self.item_type,
            Body::Tombstone => true,
        };
        if fields_match && body_matches {
            Ok(())
        } else {
            Err(VaultError::Integrity)
        }
    }
}

#[cfg(test)]
mod tests;
