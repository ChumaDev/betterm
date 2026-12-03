//! The host commands of the facade: list, add, update and remove, and the records they write.

use betterm_vault::{Group, Host as VaultHost, HostAuth as VaultAuth, ItemId, Vault};
use uuid::Uuid;

use crate::error::CoreError;
use crate::host::{self, HostInput, HostView};
use crate::session::locked;

use super::{Betterm, not_implemented, parse_id};

impl Betterm {
    /// Lists the hosts in id order, each with the name of its group.
    ///
    /// A host whose record cannot be read fails the whole list. A host with a prompt or an agent login has no view
    /// yet, so it is left out. ARCHITECTURE section 7.3 says the same of an agent login.
    ///
    /// # Errors
    ///
    /// Returns `vault-locked` or `vault-absent` when the vault is not open. Returns `vault-fork` when a host has two
    /// different versions that the user has not chosen between yet, and the code of the failure for any other record
    /// that cannot be read.
    pub fn list_hosts(&self) -> Result<Vec<HostView>, CoreError> {
        self.vault.with_open(|vault| {
            let groups = host::group_names(vault.groups()?);
            Ok(host::host_views(vault.hosts()?, &groups))
        })
    }

    /// Stores a host and returns its view. A key login is stored in its own key record, and a group name is found
    /// among the stored groups or creates one.
    ///
    /// # Errors
    ///
    /// Returns `vault-locked` or `vault-absent` when the vault is not open, `invalid-input` when a field cannot
    /// connect, such as an empty host name, a blank group name, or a port of zero, and when `auth` is `None`. A
    /// refused input stores nothing.
    pub fn add_host(&self, input: HostInput) -> Result<HostView, CoreError> {
        self.vault
            .with_open(|vault| write_host(vault, Uuid::now_v7(), input, None))
    }

    /// Replaces the fields of a stored host and returns its view. An `auth` of `None` keeps the stored secret. A
    /// new key login replaces the old key record, which is removed when no host refers to it any more. Connections
    /// that are open keep the host they were made with.
    ///
    /// # Errors
    ///
    /// Returns `vault-locked` or `vault-absent` when the vault is not open, `not-found` for an unknown host, and
    /// `invalid-input` for a field that cannot connect, or for a blank group name. It returns `not-implemented` for a
    /// stored agent login, because the view has no agent kind yet. Nothing is written in that case.
    pub fn update_host(&self, host_id: &str, input: HostInput) -> Result<HostView, CoreError> {
        let (host, view) = self.vault.with_open(|vault| {
            let host = parse_id(host_id)?;
            let stored = vault.get_host(host::item_id(host))?;
            let previous_key = key_of(&stored.auth);
            let view = write_host(vault, host, input, Some(stored.auth))?;
            release_key(vault, previous_key);
            Ok((host, view))
        })?;
        // The fingerprint of an earlier attempt named the old target, so it no longer applies.
        locked(&self.pending_trust).remove(&host);
        Ok(view)
    }

    /// Removes a host from the vault, and the key record of its key login when no other host refers to that key.
    /// Its known-host key stays, and so do its open sessions.
    ///
    /// # Errors
    ///
    /// Returns `vault-locked` or `vault-absent` when the vault is not open, and `not-found` when no host has that id.
    pub fn remove_host(&self, host_id: &str) -> Result<(), CoreError> {
        let host = self.vault.with_open(|vault| {
            let host = parse_id(host_id)?;
            let key = key_of(&vault.get_host(host::item_id(host))?.auth);
            vault.remove_host(host::item_id(host))?;
            release_key(vault, key);
            Ok(host)
        })?;
        locked(&self.pending_trust).remove(&host);
        Ok(())
    }
}

/// Stores one host with the records it refers to, and returns its view. The input is checked, and the view is
/// built, before any write, so a refused input writes nothing. Then the group is found or created, the key record of
/// a key login is stored, and the host is stored last. If that last write fails, the key record just stored is
/// released again.
pub(super) fn write_host(
    vault: &mut Vault,
    id: Uuid,
    input: HostInput,
    kept: Option<VaultAuth>,
) -> Result<HostView, CoreError> {
    let host::HostRecords {
        mut host,
        key,
        group,
    } = host::host_records(id, input, kept)?;
    let view = host::host_view(&host, group.as_deref()).ok_or_else(not_implemented)?;
    if let Some(name) = &group {
        host.group = Some(group_id(vault, name)?);
    }
    let new_key = key.as_ref().map(|key| key.id);
    if let Some(key) = key {
        vault.put_ssh_key(key)?;
    }
    if let Err(error) = vault.put_host(host) {
        release_key(vault, new_key);
        return Err(error.into());
    }
    Ok(view)
}

/// The id of the stored group with this exact name. The group is created when no stored group has the name.
fn group_id(vault: &mut Vault, name: &str) -> Result<ItemId, CoreError> {
    if let Some(group) = vault.get_group_by_name(name)? {
        return Ok(group.id);
    }
    let id = host::item_id(Uuid::now_v7());
    vault.put_group(Group {
        id,
        name: name.to_owned(),
    })?;
    Ok(id)
}

/// The key record that a login refers to, or `None` for a login with no key.
pub(super) fn key_of(auth: &VaultAuth) -> Option<ItemId> {
    match auth {
        VaultAuth::Key(key) => Some(*key),
        VaultAuth::Password(_) | VaultAuth::Prompt | VaultAuth::Agent => None,
    }
}

/// Removes the key record `key` when no host refers to it. A key that a host still refers to stays, and so does a
/// key that is already gone. A failure to remove is ignored: the change to the host is stored already, so the command
/// still succeeds, and the key stays as an unreferenced record.
fn release_key(vault: &mut Vault, key: Option<ItemId>) {
    if let Some(key) = key {
        let _ = vault.remove_ssh_key(key);
    }
}

/// The name and host name of each stored host.
pub(super) fn names_of(hosts: &[VaultHost]) -> Vec<(String, String)> {
    hosts
        .iter()
        .map(|host| (host.name.clone(), host.hostname.clone()))
        .collect()
}
