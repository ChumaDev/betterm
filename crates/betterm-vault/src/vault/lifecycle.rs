//! Vault creation and restore: the new vault file, its Vault Key and its wraps (ADR 0005, ADR 0006).

use betterm_crypto::RecoveryKey;

use super::*;

impl Vault {
    /// Creates a vault at `path` with the desktop Argon2id defaults (ADR 0009). Returns the open vault
    /// and the recovery code, which the caller shows once.
    ///
    /// # Errors
    ///
    /// Returns [`VaultError::AlreadyExists`] if anything is at `path`, [`VaultError::Crypto`] if the
    /// random source or the KDF fails, and [`VaultError::Io`] if the file cannot be written.
    pub fn create(path: &Path, password: SecretString) -> Result<(Self, RecoveryCode), VaultError> {
        Self::create_with_kdf(path, password, DESKTOP_KDF_DEFAULTS)
    }

    /// Creates a vault with explicit Argon2id costs. The costs are checked against the ADR 0009 bounds
    /// before any memory is allocated.
    ///
    /// # Errors
    ///
    /// As [`Vault::create`], and [`VaultError::Crypto`] for costs outside the bounds.
    pub fn create_with_kdf(
        path: &Path,
        password: SecretString,
        kdf: KdfParams,
    ) -> Result<(Self, RecoveryCode), VaultError> {
        Self::create_with_writer(path, password, kdf, new_writer()?)
    }

    /// Creates a vault whose first header is written by `writer`, the device that creates it (ADR 0011, D2). The costs
    /// are as `create_with_kdf`.
    ///
    /// # Errors
    ///
    /// As [`Vault::create_with_kdf`].
    pub fn create_with_writer(
        path: &Path,
        password: SecretString,
        kdf: KdfParams,
        writer: WriterId,
    ) -> Result<(Self, RecoveryCode), VaultError> {
        if file::exists(path)? {
            return Err(VaultError::AlreadyExists);
        }
        validate_kdf_params(&kdf)?;
        let vault_id = VaultId(random_array::<16>()?);
        let salt = random_array::<SALT_LEN>()?;
        let vault_key = new_vault_key()?;
        let recovery_key = generate_recovery_key()?;
        let code = encode_recovery_key(&recovery_key);
        let wrap_key = derive_folder_wrap_key(&password, &salt, &kdf)?;
        drop(password);

        let mut header = HeaderState {
            vault_id,
            header_id: HeaderId(random_array::<16>()?),
            writer,
            // The genesis header is not a rotation attempt, so it carries the zero id (ADR 0011, D2).
            attempt_id: [0; ATTEMPT_ID_LEN],
            parents: Vec::new(),
            header_revision: 1,
            kdf,
            salt,
            password_wrap: Vec::new(),
            recovery_wrap: Vec::new(),
            mac: [0; file::MAC_LEN],
        };
        header.password_wrap = wrap_slot(
            wrap_key.expose_bytes(),
            SLOT_LABEL_PASSWORD,
            &header,
            &vault_key,
        )?;
        header.recovery_wrap = wrap_slot(
            recovery_key.expose_bytes(),
            SLOT_LABEL_RECOVERY,
            &header,
            &vault_key,
        )?;
        seal_header(&vault_key, &mut header, 0)?;

        let bytes = file::encode(&header, &[])?;
        file::write_atomic(path, &bytes)?;
        let vault = Self {
            path: path.to_owned(),
            header,
            vault_key,
            records: Vec::new(),
            entries: Vec::new(),
        };
        Ok((vault, RecoveryCode(code)))
    }

    /// Restores access with the recovery code and sets a new password (ADR 0006, Restore on a new
    /// device). The Vault Key and the recovery wrap do not change. The KDF salt and costs are kept. The
    /// header revision increases by one, and the password slot is rewritten.
    ///
    /// # Errors
    ///
    /// Returns [`VaultError::RecoveryInvalid`] for a malformed code or a code that does not open this
    /// vault, and the errors of [`Vault::open`] for the rest.
    pub fn restore(
        path: &Path,
        recovery_code: SecretString,
        new_password: SecretString,
        writer: WriterId,
    ) -> Result<Self, VaultError> {
        let file = file::parse(&file::read(path)?)?;
        let recovery_key =
            decode_recovery_key(&recovery_code).map_err(|_| VaultError::RecoveryInvalid)?;
        drop(recovery_code);
        // The successor is written by the restoring device, as `writer`. It names the header it changes as its only
        // parent (ADR 0011, D2 and D3). A copy of the vault file must never keep the writer of the device that made it.
        let parents = vec![file.header.header_id];
        Self::restore_with_key(
            path,
            file,
            recovery_key,
            new_password,
            writer,
            parents,
            false,
        )
    }

    /// Opens a parsed file with its recovery key and sets a new password. The new header is a successor: `parents` are
    /// the headers it names (ADR 0011, D3), `writer` is the device that writes it, and `create_new` writes the file only
    /// if nothing is at `path` (a joining device, ADR 0011, D2 and D3).
    pub(super) fn restore_with_key(
        path: &Path,
        file: VaultFile,
        recovery_key: RecoveryKey,
        new_password: SecretString,
        writer: WriterId,
        parents: Vec<HeaderId>,
        create_new: bool,
    ) -> Result<Self, VaultError> {
        let vault_key = unwrap_slot(
            recovery_key.expose_bytes(),
            SLOT_LABEL_RECOVERY,
            &file.header,
            &file.header.recovery_wrap,
        )
        .map_err(|_| VaultError::RecoveryInvalid)?;
        drop(recovery_key);
        let mut vault = Self::load(path, file, vault_key)?;

        let mut header = vault.header.clone();
        // A password change is a successor of the header it changes (ADR 0011, D3). It keeps the attempt id (ADR 0011,
        // D2) and is written by `writer`.
        header.writer = writer;
        header.header_id = HeaderId(random_array::<16>()?);
        header.parents = parents;
        header.header_revision = header
            .header_revision
            .checked_add(1)
            .ok_or(VaultError::Format)?;
        let wrap_key = derive_folder_wrap_key(&new_password, &header.salt, &header.kdf)?;
        drop(new_password);
        header.password_wrap = wrap_slot(
            wrap_key.expose_bytes(),
            SLOT_LABEL_PASSWORD,
            &header,
            &vault.vault_key,
        )?;
        seal_header(&vault.vault_key, &mut header, vault.records.len())?;
        {
            let records: Vec<&RecordEnvelope> = vault.records.iter().collect();
            let bytes = file::encode(&header, &records)?;
            if create_new {
                file::write_new(path, &bytes)?;
            } else {
                file::write_atomic(path, &bytes)?;
            }
        }
        vault.header = header;
        Ok(vault)
    }
}
