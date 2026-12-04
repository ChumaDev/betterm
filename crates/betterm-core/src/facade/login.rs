//! The login of the facade: the stored options of a host, the verifier of one login, and the remembered
//! fingerprint of an unknown key. Connect and SFTP open both use them.

use std::sync::Arc;

use betterm_ssh::ConnectOptions;
use uuid::Uuid;

use crate::error::{CoreError, ErrorCode};
use crate::host;
use crate::known_hosts::ConnectVerifier;
use crate::session::locked;

use super::hosts::key_of;
use super::{Betterm, parse_id};

impl Betterm {
    /// The id, the login options and whether the login is a staged Quick connect target. The vault gate comes first, so
    /// a locked vault is `vault-locked`. A `size` must be non-zero when it is given. A key login loads its key record
    /// here, and the options then hold the key until the caller has connected with them.
    pub(super) fn login(
        &self,
        host_id: &str,
        size: Option<(u32, u32)>,
    ) -> Result<(Uuid, ConnectOptions, bool), CoreError> {
        self.vault.with_open(|vault| {
            let host = parse_id(host_id)?;
            if size.is_some_and(|(cols, rows)| cols == 0 || rows == 0) {
                return Err(CoreError::of(ErrorCode::InvalidInput));
            }
            // A staged Quick connect target is not in the vault, so its options come from memory.
            if let Some(options) = self.quick_options(host) {
                return Ok((host, options, true));
            }
            let stored = vault.get_host(host::item_id(host))?;
            let key = match key_of(&stored.auth) {
                Some(key_id) => vault.get_ssh_key(key_id)?,
                None => None,
            };
            Ok((host, host::login_options(stored, key)?, false))
        })
    }

    /// The verifier for one login to `host`. With `trust_host_key`, it trusts the fingerprint from the last
    /// unknown-key failure of that host, and the failure is consumed here, so one confirmation covers one attempt. A
    /// staged target's confirmed key is trusted for that connection only, and nothing is stored.
    pub(super) fn verifier_for(
        &self,
        host: Uuid,
        staged: bool,
        trust_host_key: bool,
    ) -> Arc<ConnectVerifier> {
        let confirmed = if trust_host_key {
            locked(&self.pending_trust).remove(&host)
        } else {
            None
        };
        let vault = Arc::clone(&self.vault);
        Arc::new(if staged {
            ConnectVerifier::new_session_only(vault, confirmed)
        } else {
            ConnectVerifier::new(vault, confirmed)
        })
    }

    /// Keeps the fingerprint of an unknown key, so a confirmed retry can trust it. A staged target keeps it only while it
    /// is staged. The check and the insert hold the quick table, so a discard either ran before the check, or it waits
    /// and then removes the fingerprint it finds. It returns false when nothing was kept.
    pub(super) fn remember_fingerprint(&self, host: Uuid, staged: bool, fingerprint: &str) -> bool {
        let quick = locked(&self.quick);
        if staged && !quick.contains_key(&host) {
            return false;
        }
        locked(&self.pending_trust).insert(host, fingerprint.to_owned());
        true
    }
}
