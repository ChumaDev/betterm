//! Quick connect in the facade (docs/DESIGN.md section 5.1). A staged target is a host that is never saved. Its
//! password stays in memory until its connection opens, fails for good, is discarded, or the vault locks. The host
//! entry and the password never reach the vault file. One exception: a host key the user trusts for the target is
//! stored as a known host. That record outlives the discard, and the Known hosts screen lists it. A discard or a lock
//! stops every later connect from using the target, and it cancels an attempt that is still connecting, before the
//! attempt hands its password to the SSH layer. A password handed over before that is not recalled, and the SSH layer
//! may still write it.

use std::fmt;

use betterm_secret::SecretString;
use betterm_ssh::{ConnectOptions, Credentials};
use betterm_vault::{Host as VaultHost, HostAuth as VaultAuth};
use uuid::Uuid;

use crate::error::{CoreError, ErrorCode};
use crate::host::{self, HostAuth, HostInput, HostView};
use crate::session::locked;

use super::{Betterm, parse_id};

/// A staged Quick connect target. The password is a secret, so the struct has no `Debug` derive. Its `Debug` lists
/// the non-secret field only.
pub(super) struct QuickHost {
    hostname: String,
    port: u16,
    username: String,
    password: SecretString,
}

impl fmt::Debug for QuickHost {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("QuickHost")
            .field("port", &self.port)
            .finish_non_exhaustive()
    }
}

impl Betterm {
    /// Stages a Quick connect target and returns its view. The input is checked as a host would be, so the same
    /// refusals apply. The target is kept in memory only. Nothing is written to the vault.
    ///
    /// Only a password login is accepted, and it takes no group and no tags, because a staged target is not in the
    /// host list.
    ///
    /// # Errors
    ///
    /// Returns `vault-locked` or `vault-absent` when the vault is not open. Returns `invalid-input` for a group, a
    /// tag, a key login or a missing secret, and for a field that cannot connect, such as an empty host name or a port
    /// of zero.
    pub fn stage_quick_connect(&self, input: HostInput) -> Result<HostView, CoreError> {
        self.vault.with_open(|_| {
            if input.group.is_some() || !input.tags.is_empty() {
                return Err(CoreError::of(ErrorCode::InvalidInput));
            }
            if !matches!(input.auth, Some(HostAuth::Password(_))) {
                return Err(CoreError::of(ErrorCode::InvalidInput));
            }
            let records = host::host_records(Uuid::now_v7(), input, None)?;
            let view = host::host_view(&records.host, None)
                .ok_or_else(|| CoreError::of(ErrorCode::NotImplemented))?;
            let id = parse_id(&view.id)?;
            let VaultHost {
                hostname,
                port,
                username,
                auth,
                ..
            } = records.host;
            let VaultAuth::Password(password) = auth else {
                return Err(CoreError::of(ErrorCode::InvalidInput));
            };
            let username = username.ok_or_else(|| CoreError::of(ErrorCode::InvalidInput))?;
            locked(&self.quick).insert(
                id,
                QuickHost {
                    hostname,
                    port,
                    username,
                    password,
                },
            );
            Ok(view)
        })
    }

    /// Forgets a staged target. The attempts to it that are still connecting are cancelled with it. A target that is
    /// not staged is not an error, so a repeated discard is safe.
    ///
    /// # Errors
    ///
    /// Returns `not-found` when the id is not a UUID.
    pub fn discard_quick_connect(&self, host_id: &str) -> Result<(), CoreError> {
        let id = parse_id(host_id)?;
        self.forget_quick(id);
        Ok(())
    }

    /// The login options of a staged target, or `None` when `id` is not staged. The password is copied into the
    /// options, and the copy is zeroized when the options are dropped.
    pub(super) fn quick_options(&self, id: Uuid) -> Option<ConnectOptions> {
        let table = locked(&self.quick);
        let quick = table.get(&id)?;
        let password = SecretString::new(quick.password.expose_secret().to_owned());
        Some(ConnectOptions::new(
            quick.hostname.clone(),
            quick.port,
            quick.username.clone(),
            Credentials::Password(password),
        ))
    }

    /// Refuses a staged target for an operation that only a saved host has, such as SFTP. The vault gate comes first,
    /// so a locked vault still reports `vault-locked`.
    ///
    /// # Errors
    ///
    /// Returns `vault-locked` or `vault-absent` when the vault is not open, and `not-found` for a staged target.
    pub(super) fn refuse_staged(&self, host_id: &str) -> Result<(), CoreError> {
        self.vault.with_open(|_| {
            let id = parse_id(host_id)?;
            if locked(&self.quick).contains_key(&id) {
                return Err(CoreError::of(ErrorCode::NotFound));
            }
            Ok(())
        })
    }

    /// Forgets a staged target, the fingerprint its unknown-key retry kept, and the attempts to it that are still
    /// connecting. A stored host's fingerprint is not touched, because its id is not staged. The quick table is released
    /// before the cancel takes the attempts' gate, so the two locks are never held together.
    pub(super) fn forget_quick(&self, id: Uuid) {
        let removed = locked(&self.quick).remove(&id);
        if removed.is_some() {
            locked(&self.pending_trust).remove(&id);
            self.attempts.cancel_staged(id, ErrorCode::NotFound);
        }
    }

    /// Forgets every staged target and their fingerprints. A lock calls it.
    pub(super) fn forget_all_quick(&self) {
        let ids: Vec<Uuid> = locked(&self.quick).drain().map(|(id, _)| id).collect();
        let mut pending = locked(&self.pending_trust);
        for id in ids {
            pending.remove(&id);
        }
    }
}
