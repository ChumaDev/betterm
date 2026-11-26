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
    /// `record_id`, `revision`, and `parents` must equal the envelope fields. An item body must
    /// belong to `item_id` and have `item_type`. Any mismatch is `VaultError::Integrity` for this record.
    ///
    /// # Errors
    ///
    /// Returns [`VaultError::Integrity`] on any mismatch.
    pub fn check_against(&self, envelope: &RecordEnvelope) -> Result<(), VaultError> {
        let fields_match = self.record_id == envelope.record_id
            && self.revision == envelope.revision
            && self.parents == envelope.parents;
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
mod tests {
    use betterm_sync::NONCE_LEN;

    use super::*;

    fn envelope() -> RecordEnvelope {
        RecordEnvelope {
            record_id: RecordId([1; 16]),
            revision: 3,
            parents: vec![RecordId([4; 16]), RecordId([5; 16])],
            key_epoch: 1,
            envelope_version: 1,
            nonce: [0; NONCE_LEN],
            ciphertext: Vec::new(),
        }
    }

    fn setting_payload() -> Payload {
        Payload {
            record_id: RecordId([1; 16]),
            item_id: ItemId([2; 16]),
            item_type: ItemType::Setting,
            parents: vec![RecordId([4; 16]), RecordId([5; 16])],
            revision: 3,
            body: Body::Item(Item::Setting(Setting {
                id: ItemId([2; 16]),
                key: "theme".to_owned(),
                value: "dark".to_owned(),
            })),
        }
    }

    #[test]
    fn matching_payload_passes() {
        assert_eq!(setting_payload().check_against(&envelope()), Ok(()));
    }

    #[test]
    fn each_repeated_envelope_field_must_equal_the_payload() {
        let mut env = envelope();
        env.record_id = RecordId([9; 16]);
        assert_eq!(
            setting_payload().check_against(&env),
            Err(VaultError::Integrity)
        );

        let mut env = envelope();
        env.revision = 2;
        assert_eq!(
            setting_payload().check_against(&env),
            Err(VaultError::Integrity)
        );

        let mut env = envelope();
        env.parents.pop();
        assert_eq!(
            setting_payload().check_against(&env),
            Err(VaultError::Integrity)
        );
    }

    #[test]
    fn envelope_epoch_and_version_do_not_affect_the_payload_check() {
        let mut env = envelope();
        env.key_epoch = 7;
        env.envelope_version = 9;
        assert_eq!(setting_payload().check_against(&env), Ok(()));
    }

    #[test]
    fn body_type_must_match_the_payload_item_type() {
        let mut payload = setting_payload();
        payload.item_type = ItemType::Host;
        assert_eq!(
            payload.check_against(&envelope()),
            Err(VaultError::Integrity)
        );
    }

    #[test]
    fn body_item_must_belong_to_the_payload_item() {
        let mut payload = setting_payload();
        payload.item_id = ItemId([7; 16]);
        assert_eq!(
            payload.check_against(&envelope()),
            Err(VaultError::Integrity)
        );
    }

    #[test]
    fn tombstone_checks_only_the_repeated_fields() {
        let payload = Payload {
            body: Body::Tombstone,
            ..setting_payload()
        };
        assert_eq!(payload.check_against(&envelope()), Ok(()));
        let mut env = envelope();
        env.revision = 99;
        assert_eq!(payload.check_against(&env), Err(VaultError::Integrity));
    }
}
