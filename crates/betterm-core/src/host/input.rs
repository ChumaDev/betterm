//! What the UI sends to add or update a host: [`HostInput`], and its validation.

use core::fmt;

use serde::{Deserialize, Deserializer};

use crate::error::{CoreError, ErrorCode};

use super::auth::HostAuth;
use super::wire::WireAuth;

/// What the UI sends to add or update a host. It is the contract's `HostInput`, and it deserializes from camelCase
/// JSON.
///
/// `auth` is `None` when the UI sends `null`. `add_host` refuses that. `update_host` keeps the stored secret.
///
/// `Debug` shows the port and the kind of login. It omits the name, the host name, the user name, and the
/// secrets.
pub struct HostInput {
    /// The label shown in the UI.
    pub name: String,
    /// The group the host sits in, or `None`. The group is found by its exact name, or created when no group has it.
    pub group: Option<String>,
    /// The host name or address.
    pub hostname: String,
    /// The TCP port.
    pub port: u16,
    /// The user name to log in as.
    pub username: String,
    /// Free-form tags.
    pub tags: Vec<String>,
    /// The login secret, or `None` to keep the stored secret. Only an update accepts `None`.
    pub auth: Option<HostAuth>,
}

/// The JSON form of [`HostInput`]. It is private, and its only job is to read the input.
///
/// This is the one derived serde impl near a secret. It has no `Serialize`, and every secret field inside it is a
/// secret type.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct WireHostInput {
    name: String,
    group: Option<String>,
    hostname: String,
    port: u16,
    username: String,
    tags: Vec<String>,
    auth: Option<WireAuth>,
}

impl<'de> Deserialize<'de> for HostInput {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        WireHostInput::deserialize(deserializer).map(|wire| Self {
            name: wire.name,
            group: wire.group,
            hostname: wire.hostname,
            port: wire.port,
            username: wire.username,
            tags: wire.tags,
            auth: wire.auth.map(HostAuth::from),
        })
    }
}

impl fmt::Debug for HostInput {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HostInput")
            .field("port", &self.port)
            .field("auth", &self.auth.as_ref().map(HostAuth::kind))
            .finish_non_exhaustive()
    }
}

impl HostInput {
    /// Refuses input that cannot connect: an empty name, host name, user name, or group name, a host name with
    /// spaces or control characters, a port of zero, or an empty key. It does not require `auth`, because an update
    /// may keep the stored secret. The error carries no detail, so it names no field.
    pub(crate) fn validate(&self) -> Result<(), CoreError> {
        let blank = |text: &str| text.trim().is_empty();
        let bad_hostname = self
            .hostname
            .chars()
            .any(|c| c.is_whitespace() || c.is_control());
        let empty_key = matches!(
            self.auth.as_ref(),
            Some(HostAuth::Key { key_pem, .. }) if key_pem.expose_secret().is_empty()
        );
        let blank_group = self.group.as_deref().is_some_and(blank);
        if blank(&self.name)
            || blank(&self.hostname)
            || blank(&self.username)
            || blank_group
            || bad_hostname
            || self.port == 0
            || empty_key
        {
            return Err(CoreError::of(ErrorCode::InvalidInput));
        }
        Ok(())
    }
}
