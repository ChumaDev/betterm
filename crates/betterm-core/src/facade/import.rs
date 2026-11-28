//! The OpenSSH config import of the facade: it reads the plan, then writes the hosts it keeps.

use uuid::Uuid;

use crate::error::CoreError;
use crate::ssh_import::{self, Environment, ImportResult};

use super::Betterm;
use super::hosts::{names_of, write_host};

impl Betterm {
    /// Imports the hosts of an OpenSSH config file. `path` names the file, and `None` names `.ssh/config` in the
    /// home directory of the local user. Each concrete `Host` alias becomes a host, with its key read from the
    /// identity file it names. An alias that is already stored under the same name and host name is left out. Every
    /// other alias that is not imported is listed in `skipped` with its reason.
    ///
    /// Key files are read here, and the bytes stay in secret types. No key is parsed or decrypted. Each imported key
    /// is stored in its own key record, as a key login is.
    ///
    /// # Errors
    ///
    /// Returns `vault-locked` or `vault-absent` when the vault is not open. Returns `not-found` when the file or the
    /// home directory is missing, `permission-denied` when the file cannot be read, and `invalid-input` for a path
    /// that is empty, a file that is too large, or a config with a bad `Port`. Nothing is added when the import
    /// fails before its writes.
    pub fn import_ssh_config(&self, path: Option<&str>) -> Result<ImportResult, CoreError> {
        let existing = self.stored_names()?;
        let home = ssh_import::home_dir();
        let local_user = ssh_import::local_user_name();
        let config = ssh_import::config_path(path, home.as_deref())?;
        let text = ssh_import::read_config(&config)?;
        let env = Environment {
            home: home.as_deref(),
            local_user: local_user.as_deref(),
        };
        self.import_text(&text, &env, &existing)
    }

    /// The name and host name of every stored host. The import uses them to skip a host it has already stored.
    pub(super) fn stored_names(&self) -> Result<Vec<(String, String)>, CoreError> {
        self.vault.with_open(|vault| Ok(names_of(&vault.hosts()?)))
    }

    /// Plans the import of a config text and adds its hosts. The plan reads the keys first, and every candidate is
    /// checked before any write, so an import that fails on a bad `Port` or a blank field adds nothing.
    pub(super) fn import_text(
        &self,
        text: &str,
        env: &Environment<'_>,
        existing: &[(String, String)],
    ) -> Result<ImportResult, CoreError> {
        let plan = ssh_import::plan(text, env, |alias, hostname| {
            existing
                .iter()
                .any(|(name, host)| name == alias && host == hostname)
        })?;
        let mut candidates = Vec::with_capacity(plan.candidates.len());
        for candidate in plan.candidates {
            candidate.validate()?;
            candidates.push((Uuid::now_v7(), candidate));
        }
        let imported = self.vault.with_open(|vault| {
            // The check repeats under the lock, so two imports at once cannot store one host twice.
            let mut stored = names_of(&vault.hosts()?);
            let mut views = Vec::new();
            for (id, candidate) in candidates {
                if stored.iter().any(|(name, hostname)| {
                    *name == candidate.name && *hostname == candidate.hostname
                }) {
                    continue;
                }
                stored.push((candidate.name.clone(), candidate.hostname.clone()));
                views.push(write_host(vault, id, candidate, None)?);
            }
            Ok(views)
        })?;
        Ok(ImportResult {
            imported,
            skipped: plan.skipped,
        })
    }
}
