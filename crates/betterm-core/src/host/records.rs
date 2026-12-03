//! The vault records one host input turns into. Building them writes nothing.

use betterm_vault::{Host as VaultHost, HostAuth as VaultAuth, ItemId, SshKey};
use uuid::Uuid;

use crate::error::{CoreError, ErrorCode};

use super::auth::HostAuth;
use super::input::HostInput;

/// The vault id of a host. A host id is a UUID v7, and the vault item id is the same 16 bytes.
pub(crate) fn item_id(id: Uuid) -> ItemId {
    ItemId(id.into_bytes())
}

/// The records one host input turns into. Nothing is written by the functions that build it.
pub(crate) struct HostRecords {
    /// The host record. Its `group` is `None` until the caller resolves [`HostRecords::group`] to an id.
    pub(crate) host: VaultHost,
    /// The key record of a key login. The host refers to it by id, and it is `None` for a password login.
    pub(crate) key: Option<SshKey>,
    /// The group name the input names, or `None`.
    pub(crate) group: Option<String>,
}

/// Builds the records of a host from input that the caller has not checked yet. `kept` is the login the host keeps
/// when the input sends none (an update); an add passes `None`, and then the input must carry a secret.
///
/// A key login gets a new key record. Its name is the host's label followed by " key", and its PEM and passphrase
/// are moved into it, so no copy is made.
///
/// # Errors
///
/// Returns `invalid-input` for input that fails [`HostInput::validate`], or for a missing login with no kept login
/// to use.
pub(crate) fn host_records(
    id: Uuid,
    input: HostInput,
    kept: Option<VaultAuth>,
) -> Result<HostRecords, CoreError> {
    input.validate()?;
    let HostInput {
        name,
        group,
        hostname,
        port,
        username,
        tags,
        auth,
    } = input;
    let (auth, key) = match auth {
        Some(HostAuth::Password(password)) => (VaultAuth::Password(password), None),
        Some(HostAuth::Key {
            key_pem,
            passphrase,
        }) => {
            let key_id = item_id(Uuid::now_v7());
            let key = SshKey {
                id: key_id,
                name: format!("{name} key"),
                pem: key_pem,
                passphrase,
            };
            (VaultAuth::Key(key_id), Some(key))
        }
        None => (
            kept.ok_or_else(|| CoreError::of(ErrorCode::InvalidInput))?,
            None,
        ),
    };
    Ok(HostRecords {
        host: VaultHost {
            id: item_id(id),
            name,
            group: None,
            hostname,
            port,
            username: Some(username),
            tags,
            auth,
        },
        key,
        group,
    })
}
