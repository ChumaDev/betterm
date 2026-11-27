use argon2::{Algorithm, Argon2, Params, Version};
use betterm_secret::{SecretBytes, SecretString};
use hkdf::Hkdf;
use sha2::Sha256;
use zeroize::Zeroizing;

use crate::constants::{
    ARGON2ID_CEILING_ITERATIONS, ARGON2ID_CEILING_MEMORY_KIB, ARGON2ID_CEILING_PARALLELISM,
    ARGON2ID_FLOOR_ITERATIONS, ARGON2ID_FLOOR_MEMORY_KIB, ARGON2ID_FLOOR_PARALLELISM, INFO_HEADER,
    INFO_MANIFEST, INFO_RECOVERY_AUTH, INFO_WRAP, KEY_LEN, MIN_KDF_SALT_LEN,
};
use crate::{
    CryptoError, LocalUnlockKey, ManifestKey, RecoveryAuthKey, RecoveryKey, VaultKey, WrapKey,
};

/// Argon2id cost parameters. They are stored in the folder header or pinned on the device.
/// The server never supplies them (ADR 0005).
///
/// Deserializing a value does not check the bounds. Call [`validate_kdf_params`] before use.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct KdfParams {
    /// Memory cost in KiB.
    pub memory_kib: u32,
    /// Number of passes.
    pub iterations: u32,
    /// Degree of parallelism.
    pub parallelism: u32,
}

/// Checks Argon2id parameters against the floor and ceiling of ADR 0009.
///
/// Every function that runs Argon2id calls this first, so out-of-range
/// parameters are rejected before any memory is allocated.
///
/// # Errors
///
/// Returns [`CryptoError::KdfParamsOutOfRange`] when any field is below its
/// floor or above its ceiling. The boundary values themselves are accepted.
pub fn validate_kdf_params(params: &KdfParams) -> Result<(), CryptoError> {
    let memory_ok =
        (ARGON2ID_FLOOR_MEMORY_KIB..=ARGON2ID_CEILING_MEMORY_KIB).contains(&params.memory_kib);
    let iterations_ok =
        (ARGON2ID_FLOOR_ITERATIONS..=ARGON2ID_CEILING_ITERATIONS).contains(&params.iterations);
    let parallelism_ok =
        (ARGON2ID_FLOOR_PARALLELISM..=ARGON2ID_CEILING_PARALLELISM).contains(&params.parallelism);
    if memory_ok && iterations_ok && parallelism_ok {
        Ok(())
    } else {
        Err(CryptoError::KdfParamsOutOfRange)
    }
}

/// Derives the Wrap Key of a folder vault: Argon2id(password, header salt, header parameters).
///
/// The output is a [`WrapKey`]. ADR 0002 (folder vault hierarchy) names the Argon2id output of a
/// folder vault as the Wrap Key, and the Wrap Key wraps the Vault Key in the password slot (ADR 0006).
///
/// The parameters are validated first, then the salt is checked against `MIN_KDF_SALT_LEN`. Only
/// after both checks does Argon2id run (version 0x13, 32-byte output).
///
/// # Errors
///
/// Returns [`CryptoError::KdfParamsOutOfRange`] for parameters outside the bounds,
/// [`CryptoError::SaltTooShort`] for a salt shorter than 16 bytes, or
/// [`CryptoError::KeyDerivation`] if the primitive fails.
pub fn derive_folder_wrap_key(
    password: &SecretString,
    salt: &[u8],
    params: &KdfParams,
) -> Result<WrapKey, CryptoError> {
    validate_kdf_params(params)?;
    check_salt(salt)?;
    let output = argon2id(password, salt, params)?;
    Ok(WrapKey::from_bytes(*output))
}

/// Derives the Local Unlock Key: Argon2id(password, device salt, local parameters).
///
/// The output is a [`LocalUnlockKey`] (ADR 0005, Local unlock cache). The device salt is random per
/// device and held in the OS keychain. It is never sent to a server. The checks and the primitive are
/// the same as [`derive_folder_wrap_key`].
///
/// # Errors
///
/// Returns [`CryptoError::KdfParamsOutOfRange`] for parameters outside the bounds,
/// [`CryptoError::SaltTooShort`] for a salt shorter than 16 bytes, or
/// [`CryptoError::KeyDerivation`] if the primitive fails.
pub fn derive_local_unlock_key(
    password: &SecretString,
    device_salt: &[u8],
    params: &KdfParams,
) -> Result<LocalUnlockKey, CryptoError> {
    validate_kdf_params(params)?;
    check_salt(device_salt)?;
    let output = argon2id(password, device_salt, params)?;
    Ok(LocalUnlockKey::from_bytes(*output))
}

/// Derives the Wrap Key of a server account from the OPAQUE export key:
/// HKDF-SHA256 with info [`INFO_WRAP`] and no salt (CLAUDE.md rule 10).
///
/// # Errors
///
/// Returns [`CryptoError::KeyDerivation`] if the primitive fails.
pub fn derive_account_wrap_key(export_key: &SecretBytes) -> Result<WrapKey, CryptoError> {
    let output = hkdf_sha256_32(export_key.expose_secret(), INFO_WRAP)?;
    Ok(WrapKey::from_bytes(*output))
}

/// Derives the RecoveryAuthKey from the Recovery Key: HKDF-SHA256 with info
/// [`INFO_RECOVERY_AUTH`] and no salt. Uses no Argon2 because the Recovery Key is 256-bit random.
///
/// # Errors
///
/// Returns [`CryptoError::KeyDerivation`] if the primitive fails.
pub fn derive_recovery_auth_key(
    recovery_key: &RecoveryKey,
) -> Result<RecoveryAuthKey, CryptoError> {
    let output = hkdf_sha256_32(recovery_key.expose_bytes(), INFO_RECOVERY_AUTH)?;
    Ok(RecoveryAuthKey::from_bytes(*output))
}

/// Derives the Manifest Key from the Vault Key: HKDF-SHA256 with info [`INFO_MANIFEST`] and no salt.
///
/// # Errors
///
/// Returns [`CryptoError::KeyDerivation`] if the primitive fails.
pub fn derive_manifest_key(vault_key: &VaultKey) -> Result<ManifestKey, CryptoError> {
    let output = hkdf_sha256_32(vault_key.expose_bytes(), INFO_MANIFEST)?;
    Ok(ManifestKey::from_bytes(*output))
}

/// Derives the header MAC key from the Vault Key: HKDF-SHA256 with info [`INFO_HEADER`] and no salt.
///
/// The key is private to the crate. [`crate::header_mac`] is the only user.
pub(crate) fn derive_header_mac_key(
    vault_key: &VaultKey,
) -> Result<Zeroizing<[u8; KEY_LEN]>, CryptoError> {
    hkdf_sha256_32(vault_key.expose_bytes(), INFO_HEADER)
}

/// Rejects a salt shorter than [`MIN_KDF_SALT_LEN`] (ADR 0009, rule 1).
fn check_salt(salt: &[u8]) -> Result<(), CryptoError> {
    if salt.len() < MIN_KDF_SALT_LEN {
        Err(CryptoError::SaltTooShort)
    } else {
        Ok(())
    }
}

/// Runs Argon2id, version 0x13, with a 32-byte output. Callers validate the parameters first.
///
/// The output is zeroized on drop. The argon2 crate keeps its memory blocks in its own buffers, and
/// those are not zeroized (ADR 0009, known gaps).
fn argon2id(
    password: &SecretString,
    salt: &[u8],
    params: &KdfParams,
) -> Result<Zeroizing<[u8; KEY_LEN]>, CryptoError> {
    let argon_params = Params::new(
        params.memory_kib,
        params.iterations,
        params.parallelism,
        Some(KEY_LEN),
    )
    .map_err(|_| CryptoError::KeyDerivation)?;
    let context = Argon2::new(Algorithm::Argon2id, Version::V0x13, argon_params);
    let mut output = Zeroizing::new([0u8; KEY_LEN]);
    context
        .hash_password_into(
            password.expose_secret().as_bytes(),
            salt,
            output.as_mut_slice(),
        )
        .map_err(|_| CryptoError::KeyDerivation)?;
    Ok(output)
}

/// HKDF-SHA256 with no salt and a 32-byte output. `info` is one of the labels in `constants`.
fn hkdf_sha256_32(ikm: &[u8], info: &[u8]) -> Result<Zeroizing<[u8; KEY_LEN]>, CryptoError> {
    let mut output = Zeroizing::new([0u8; KEY_LEN]);
    hkdf_sha256(None, ikm, info, output.as_mut_slice())?;
    Ok(output)
}

/// HKDF-SHA256 extract and expand (RFC 5869). Production code passes no salt. The known-answer
/// tests pass the RFC 5869 salt, so the same code path is checked against the RFC.
pub(crate) fn hkdf_sha256(
    salt: Option<&[u8]>,
    ikm: &[u8],
    info: &[u8],
    okm: &mut [u8],
) -> Result<(), CryptoError> {
    let hkdf = Hkdf::<Sha256>::new(salt, ikm);
    hkdf.expand(info, okm)
        .map_err(|_| CryptoError::KeyDerivation)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::constants::{DESKTOP_KDF_DEFAULTS, MOBILE_KDF_DEFAULTS};

    fn params(memory_kib: u32, iterations: u32, parallelism: u32) -> KdfParams {
        KdfParams {
            memory_kib,
            iterations,
            parallelism,
        }
    }

    #[test]
    fn floor_values_are_accepted() {
        assert_eq!(validate_kdf_params(&params(64 * 1024, 3, 1)), Ok(()));
    }

    #[test]
    fn one_step_below_the_floor_is_rejected_for_each_field() {
        let memory = params(64 * 1024 - 1, 3, 1);
        let iterations = params(64 * 1024, 2, 1);
        let parallelism = params(64 * 1024, 3, 0);
        for bad in [memory, iterations, parallelism] {
            assert_eq!(
                validate_kdf_params(&bad),
                Err(CryptoError::KdfParamsOutOfRange),
                "{bad:?}"
            );
        }
    }

    #[test]
    fn ceiling_values_are_accepted() {
        assert_eq!(validate_kdf_params(&params(1024 * 1024, 10, 16)), Ok(()));
    }

    #[test]
    fn one_step_above_the_ceiling_is_rejected_for_each_field() {
        let memory = params(1024 * 1024 + 1, 10, 16);
        let iterations = params(1024 * 1024, 11, 16);
        let parallelism = params(1024 * 1024, 10, 17);
        for bad in [memory, iterations, parallelism] {
            assert_eq!(
                validate_kdf_params(&bad),
                Err(CryptoError::KdfParamsOutOfRange),
                "{bad:?}"
            );
        }
    }

    #[test]
    fn platform_defaults_pass_validation() {
        assert_eq!(validate_kdf_params(&DESKTOP_KDF_DEFAULTS), Ok(()));
        assert_eq!(validate_kdf_params(&MOBILE_KDF_DEFAULTS), Ok(()));
    }

    #[test]
    fn out_of_range_parameters_fail_before_the_primitive_runs() {
        let password = SecretString::new("pw".to_owned());
        let salt = [0u8; 16];
        let too_small = params(1024, 1, 1);
        assert_eq!(
            derive_folder_wrap_key(&password, &salt, &too_small).err(),
            Some(CryptoError::KdfParamsOutOfRange)
        );
        assert_eq!(
            derive_local_unlock_key(&password, &salt, &too_small).err(),
            Some(CryptoError::KdfParamsOutOfRange)
        );
    }

    #[test]
    fn parameters_are_checked_before_the_salt() {
        // Both inputs are bad. The parameter check runs first, so its error is the one returned.
        let password = SecretString::new("pw".to_owned());
        let short_salt = [0u8; 15];
        let too_small = params(1024, 1, 1);
        assert_eq!(
            derive_folder_wrap_key(&password, &short_salt, &too_small).err(),
            Some(CryptoError::KdfParamsOutOfRange)
        );
    }

    #[test]
    fn salt_shorter_than_the_minimum_is_rejected_before_argon2_runs() {
        let password = SecretString::new("pw".to_owned());
        let short_salt = [0u8; 15];
        assert_eq!(
            derive_folder_wrap_key(&password, &short_salt, &DESKTOP_KDF_DEFAULTS).err(),
            Some(CryptoError::SaltTooShort)
        );
        assert_eq!(
            derive_local_unlock_key(&password, &short_salt, &DESKTOP_KDF_DEFAULTS).err(),
            Some(CryptoError::SaltTooShort)
        );
    }

    #[test]
    fn salt_check_accepts_the_minimum_and_longer_salts() {
        assert_eq!(check_salt(&[0u8; 15]), Err(CryptoError::SaltTooShort));
        assert_eq!(check_salt(&[0u8; 16]), Ok(()));
        assert_eq!(check_salt(&[0u8; 32]), Ok(()));
    }

    #[test]
    fn account_wrap_key_changes_with_the_export_key() {
        let first = derive_account_wrap_key(&SecretBytes::new(vec![1u8; 64])).expect("derive");
        let second = derive_account_wrap_key(&SecretBytes::new(vec![2u8; 64])).expect("derive");
        assert_ne!(first.expose_bytes(), second.expose_bytes());
    }

    #[test]
    fn labelled_keys_differ_for_the_same_input_key() {
        // The same 32 bytes under the four labels must give four different keys (ADR 0006, ADR 0007).
        let ikm = [0x33u8; KEY_LEN];
        let vault = VaultKey::from_bytes(ikm);
        let manifest = derive_manifest_key(&vault).expect("manifest");
        let recovery = derive_recovery_auth_key(&RecoveryKey::from_bytes(ikm)).expect("recovery");
        let header = derive_header_mac_key(&vault).expect("header");
        assert_ne!(manifest.expose_bytes(), recovery.expose_bytes());
        assert_ne!(manifest.expose_bytes(), header.as_slice());
        assert_ne!(recovery.expose_bytes(), header.as_slice());
    }
}
