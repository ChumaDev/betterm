use betterm_secret::{SecretBytes, SecretString};

use crate::constants::{
    ARGON2ID_CEILING_ITERATIONS, ARGON2ID_CEILING_MEMORY_KIB, ARGON2ID_CEILING_PARALLELISM,
    ARGON2ID_FLOOR_ITERATIONS, ARGON2ID_FLOOR_MEMORY_KIB, ARGON2ID_FLOOR_PARALLELISM,
    INFO_MANIFEST, INFO_RECOVERY_AUTH, INFO_WRAP,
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
/// # Errors
///
/// Returns [`CryptoError::KdfParamsOutOfRange`] for parameters outside the bounds,
/// or [`CryptoError::NotImplemented`] until milestone M1.
pub fn derive_folder_wrap_key(
    password: &SecretString,
    salt: &[u8],
    params: &KdfParams,
) -> Result<WrapKey, CryptoError> {
    validate_kdf_params(params)?;
    // M1: Argon2id with the validated parameters, 32-byte output. Reject salts shorter than MIN_KDF_SALT_LEN.
    let _ = (password, salt);
    Err(CryptoError::NotImplemented)
}

/// Derives the Local Unlock Key: Argon2id(password, device salt, local parameters).
///
/// The device salt is random per device and held in the OS keychain. It is never sent to a server.
///
/// # Errors
///
/// Returns [`CryptoError::KdfParamsOutOfRange`] for parameters outside the bounds,
/// or [`CryptoError::NotImplemented`] until milestone M1.
pub fn derive_local_unlock_key(
    password: &SecretString,
    device_salt: &[u8],
    params: &KdfParams,
) -> Result<LocalUnlockKey, CryptoError> {
    validate_kdf_params(params)?;
    // M1: Argon2id with the validated parameters, 32-byte output.
    let _ = (password, device_salt);
    Err(CryptoError::NotImplemented)
}

/// Derives the Wrap Key of a server account from the OPAQUE export key:
/// HKDF-SHA256 with info [`INFO_WRAP`] and no salt.
///
/// # Errors
///
/// Returns [`CryptoError::NotImplemented`] until milestone M1.
pub fn derive_account_wrap_key(export_key: &SecretBytes) -> Result<WrapKey, CryptoError> {
    // M1: HKDF-SHA256(export key, INFO_WRAP), 32-byte output.
    let _ = (export_key, INFO_WRAP);
    Err(CryptoError::NotImplemented)
}

/// Derives the RecoveryAuthKey from the Recovery Key: HKDF-SHA256 with info
/// [`INFO_RECOVERY_AUTH`] and no salt. Uses no Argon2 because the Recovery Key is 256-bit random.
///
/// # Errors
///
/// Returns [`CryptoError::NotImplemented`] until milestone M1.
pub fn derive_recovery_auth_key(
    recovery_key: &RecoveryKey,
) -> Result<RecoveryAuthKey, CryptoError> {
    // M1: HKDF-SHA256(recovery key, INFO_RECOVERY_AUTH), 32-byte output.
    let _ = (recovery_key, INFO_RECOVERY_AUTH);
    Err(CryptoError::NotImplemented)
}

/// Derives the Manifest Key from the Vault Key: HKDF-SHA256 with info [`INFO_MANIFEST`] and no salt.
///
/// # Errors
///
/// Returns [`CryptoError::NotImplemented`] until milestone M1.
pub fn derive_manifest_key(vault_key: &VaultKey) -> Result<ManifestKey, CryptoError> {
    // M1: HKDF-SHA256(vault key, INFO_MANIFEST), 32-byte output.
    let _ = (vault_key, INFO_MANIFEST);
    Err(CryptoError::NotImplemented)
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
    fn in_range_parameters_reach_the_unimplemented_primitive() {
        let password = SecretString::new("pw".to_owned());
        let salt = [0u8; 16];
        assert_eq!(
            derive_folder_wrap_key(&password, &salt, &DESKTOP_KDF_DEFAULTS).err(),
            Some(CryptoError::NotImplemented)
        );
    }
}
