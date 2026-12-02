//! Item identifiers and item types (ARCHITECTURE section 7.3).

use betterm_crypto::CryptoError;

use crate::VaultError;

/// Length in bytes of an item id.
pub(crate) const ITEM_ID_LEN: usize = 16;

/// Identifies an item across its revisions. 16 random bytes, created with the item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ItemId(pub [u8; ITEM_ID_LEN]);

impl ItemId {
    /// Creates a new item id from the OS random source.
    ///
    /// # Errors
    ///
    /// Returns [`VaultError::Crypto`] if the OS random source fails.
    pub fn generate() -> Result<Self, VaultError> {
        let mut bytes = [0u8; ITEM_ID_LEN];
        getrandom::fill(&mut bytes).map_err(|_| VaultError::Crypto(CryptoError::RandomSource))?;
        Ok(Self(bytes))
    }
}

/// Kind of an item. The discriminant is the one-byte encoding written into the encrypted payload
/// (ARCHITECTURE section 14.2, item type encoding).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum ItemType {
    Group = 1,
    Host = 2,
    Identity = 3,
    SshKey = 4,
    Snippet = 5,
    KnownHost = 6,
    PortForward = 7,
    Setting = 8,
}

impl ItemType {
    /// The one-byte encoding written into the encrypted payload.
    #[must_use]
    pub const fn as_byte(self) -> u8 {
        self as u8
    }

    /// Parses the one-byte encoding. Returns `None` for an unknown byte.
    #[must_use]
    pub const fn from_byte(byte: u8) -> Option<Self> {
        match byte {
            1 => Some(Self::Group),
            2 => Some(Self::Host),
            3 => Some(Self::Identity),
            4 => Some(Self::SshKey),
            5 => Some(Self::Snippet),
            6 => Some(Self::KnownHost),
            7 => Some(Self::PortForward),
            8 => Some(Self::Setting),
            _ => None,
        }
    }
}
