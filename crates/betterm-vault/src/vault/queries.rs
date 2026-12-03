//! Read access to the items of an open vault, and the revision of one item.

use super::*;

impl Vault {
    /// Returns one live host, decrypted for this call.
    ///
    /// # Errors
    ///
    /// Returns [`VaultError::NotFound`] when no live host has the id.
    pub fn get_host(&self, id: ItemId) -> Result<Host, VaultError> {
        let entry = self.live_entry(id, ItemType::Host)?;
        match self.decode_head(&entry)?.body {
            Body::Item(Item::Host(host)) => Ok(host),
            _ => Err(VaultError::Format),
        }
    }

    /// Returns every live group, decrypted for this call, in id order.
    ///
    /// # Errors
    ///
    /// Returns [`VaultError::Integrity`] or [`VaultError::Format`] if a record fails on decryption.
    pub fn groups(&self) -> Result<Vec<Group>, VaultError> {
        let mut groups = Vec::new();
        for entry in self.live_entries(ItemType::Group) {
            match self.decode_head(&entry)?.body {
                Body::Item(Item::Group(group)) => groups.push(group),
                _ => return Err(VaultError::Format),
            }
        }
        groups.sort_by_key(|group| group.id.0);
        Ok(groups)
    }

    /// Returns the live group whose name equals `name`, or `None`. The match is case-sensitive and exact.
    /// When two live groups have that name, the one with the smaller id is returned.
    ///
    /// # Errors
    ///
    /// As [`Vault::groups`].
    pub fn get_group_by_name(&self, name: &str) -> Result<Option<Group>, VaultError> {
        Ok(self.groups()?.into_iter().find(|group| group.name == name))
    }

    /// Returns one live SSH key, decrypted for this call, or `None` when no live key has the id. A record
    /// that fails to decrypt is an error, not `None`.
    ///
    /// # Errors
    ///
    /// Returns [`VaultError::Integrity`] or [`VaultError::Format`] if the record fails on decryption.
    pub fn get_ssh_key(&self, id: ItemId) -> Result<Option<SshKey>, VaultError> {
        let Some(entry) = self
            .live_entries(ItemType::SshKey)
            .into_iter()
            .find(|entry| entry.item_id == id)
        else {
            return Ok(None);
        };
        match self.decode_head(&entry)?.body {
            Body::Item(Item::SshKey(key)) => Ok(Some(key)),
            _ => Err(VaultError::Format),
        }
    }

    /// Returns every live host, decrypted for this call.
    ///
    /// # Errors
    ///
    /// Returns [`VaultError::Integrity`] or [`VaultError::Format`] if a record fails on decryption.
    pub fn hosts(&self) -> Result<Vec<Host>, VaultError> {
        let mut hosts = Vec::new();
        for entry in self.live_entries(ItemType::Host) {
            match self.decode_head(&entry)?.body {
                Body::Item(Item::Host(host)) => hosts.push(host),
                _ => return Err(VaultError::Format),
            }
        }
        Ok(hosts)
    }

    /// Returns every live trusted host key, decrypted for this call.
    ///
    /// # Errors
    ///
    /// As [`Vault::hosts`].
    pub fn known_hosts(&self) -> Result<Vec<KnownHost>, VaultError> {
        let mut known = Vec::new();
        for entry in self.live_entries(ItemType::KnownHost) {
            match self.decode_head(&entry)?.body {
                Body::Item(Item::KnownHost(key)) => known.push(key),
                _ => return Err(VaultError::Format),
            }
        }
        Ok(known)
    }

    /// Returns the revision of the current head of an item, live or deleted. Informational only.
    ///
    /// # Errors
    ///
    /// Returns [`VaultError::NotFound`] when the id is not in the vault.
    pub fn revision(&self, item_id: ItemId) -> Result<u64, VaultError> {
        self.entries
            .iter()
            .find(|entry| entry.item_id == item_id)
            .map(|entry| entry.revision)
            .ok_or(VaultError::NotFound)
    }
}
