//! A host as the UI sees it, and the views of stored hosts.

use core::fmt;
use std::collections::HashMap;

use betterm_vault::{Group, Host as VaultHost, HostAuth as VaultAuth, ItemId};
use serde::Serialize;
use uuid::Uuid;

use super::auth::AuthKind;

/// A host as the UI sees it. It serializes as the contract's `HostView`, with camelCase keys.
///
/// `Debug` shows the id and the kind of login only, so no host name reaches a log.
#[derive(Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HostView {
    /// The host id, as a UUID string.
    pub id: String,
    /// The label shown in the UI.
    pub name: String,
    /// The group, or `None`.
    pub group: Option<String>,
    /// The host name or address.
    pub hostname: String,
    /// The TCP port.
    pub port: u16,
    /// The user name.
    pub username: String,
    /// The kind of login.
    pub auth_kind: AuthKind,
    /// The tags.
    pub tags: Vec<String>,
}

impl fmt::Debug for HostView {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HostView")
            .field("id", &self.id)
            .field("auth_kind", &self.auth_kind)
            .finish_non_exhaustive()
    }
}

/// The group names by id, from the stored groups. A host whose group is not in this map shows no group.
pub(crate) fn group_names(groups: Vec<Group>) -> HashMap<ItemId, String> {
    groups
        .into_iter()
        .map(|group| (group.id, group.name))
        .collect()
}

/// The view of a stored host, with the name of its group (`None` for no group). A prompt login and an agent login
/// have no view, because the contract has no kind for either. The core still connects an agent login.
pub(crate) fn host_view(host: &VaultHost, group: Option<&str>) -> Option<HostView> {
    let auth_kind = match &host.auth {
        VaultAuth::Password(_) => AuthKind::Password,
        VaultAuth::Key(_) => AuthKind::Key,
        VaultAuth::Prompt | VaultAuth::Agent => return None,
    };
    Some(HostView {
        id: Uuid::from_bytes(host.id.0).to_string(),
        name: host.name.clone(),
        group: group.map(str::to_owned),
        hostname: host.hostname.clone(),
        port: host.port,
        username: host.username.clone().unwrap_or_default(),
        auth_kind,
        tags: host.tags.clone(),
    })
}

/// The views of stored hosts in id order. Ids are UUID v7 values, so that order is creation order. `groups` names
/// the groups of the hosts.
pub(crate) fn host_views(
    mut hosts: Vec<VaultHost>,
    groups: &HashMap<ItemId, String>,
) -> Vec<HostView> {
    hosts.sort_by_key(|host| host.id.0);
    hosts
        .iter()
        .filter_map(|host| {
            let group = host
                .group
                .and_then(|group| groups.get(&group))
                .map(String::as_str);
            host_view(host, group)
        })
        .collect()
}
