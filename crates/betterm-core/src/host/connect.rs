//! The connection options of a stored host.

use betterm_ssh::{ConnectOptions, Credentials};
use betterm_vault::{Host as VaultHost, HostAuth as VaultAuth, SshKey};

use crate::error::{CoreError, ErrorCode};

/// The options for one login to a stored host. The password, or the key and its passphrase, moves into the
/// credentials, so no copy is made. `key` is the key record of a key login, and the caller loads it.
///
/// # Errors
///
/// Returns `not-found` for a key login whose key record is not given, `not-implemented` for a prompt login, which the
/// core cannot use yet, and `invalid-input` for a host with no user name.
pub(crate) fn login_options(
    host: VaultHost,
    key: Option<SshKey>,
) -> Result<ConnectOptions, CoreError> {
    let VaultHost {
        hostname,
        port,
        username,
        auth,
        ..
    } = host;
    let credentials = match auth {
        VaultAuth::Password(password) => Credentials::Password(password),
        VaultAuth::Key(_) => {
            let SshKey {
                pem, passphrase, ..
            } = key.ok_or_else(|| CoreError::of(ErrorCode::NotFound))?;
            Credentials::PrivateKey { pem, passphrase }
        }
        VaultAuth::Agent => Credentials::Agent,
        VaultAuth::Prompt => {
            return Err(CoreError::of(ErrorCode::NotImplemented));
        }
    };
    let username = username.ok_or_else(|| CoreError::of(ErrorCode::InvalidInput))?;
    Ok(ConnectOptions::new(hostname, port, username, credentials))
}
