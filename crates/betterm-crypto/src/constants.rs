//! Every numeric limit and HKDF label used by betterm-crypto.
//!
//! The values come from the decision records named beside them. The tests in
//! this module assert each value against its record, so a change here fails
//! until the record changes with it.

use crate::KdfParams;

/// Length in bytes of every symmetric key in the hierarchy.
pub const KEY_LEN: usize = 32;

// Argon2id bounds (ADR 0009, Argon2id parameters). Out-of-range values are rejected
// before any memory is allocated (see `validate_kdf_params`).

/// Floor for the memory cost: 64 MiB, in KiB.
pub const ARGON2ID_FLOOR_MEMORY_KIB: u32 = 64 * 1024;
/// Floor for the iteration count.
pub const ARGON2ID_FLOOR_ITERATIONS: u32 = 3;
/// Floor for the parallelism.
pub const ARGON2ID_FLOOR_PARALLELISM: u32 = 1;
/// Ceiling for the memory cost: 1 GiB, in KiB.
pub const ARGON2ID_CEILING_MEMORY_KIB: u32 = 1024 * 1024;
/// Ceiling for the iteration count.
pub const ARGON2ID_CEILING_ITERATIONS: u32 = 10;
/// Ceiling for the parallelism.
pub const ARGON2ID_CEILING_PARALLELISM: u32 = 16;

/// Desktop default: 128 MiB, 3 iterations, parallelism 4. Proposed, confirmed by the M1 benchmark.
pub const DESKTOP_KDF_DEFAULTS: KdfParams = KdfParams {
    memory_kib: 128 * 1024,
    iterations: 3,
    parallelism: 4,
};

/// Mobile default: 64 MiB, 3 iterations, parallelism 2. Proposed, confirmed by the M1 benchmark and the M3 phone check.
pub const MOBILE_KDF_DEFAULTS: KdfParams = KdfParams {
    memory_kib: 64 * 1024,
    iterations: 3,
    parallelism: 2,
};

/// Proposed starting value for the single OPAQUE key-stretching set (ADR 0005, ADR 0009):
/// 64 MiB, 3 iterations, parallelism 2. It has the shape of the RFC 9106 second recommended
/// profile (m = 64 MiB, t = 3, p = 4) with the parallelism lowered to 2 for mobile devices.
/// Proposed. It must be confirmed before M2 ships, with the phone check before v0.3 (ADR 0009,
/// OPAQUE key-stretching set).
pub const OPAQUE_KSF_PROPOSED: KdfParams = KdfParams {
    memory_kib: 64 * 1024,
    iterations: 3,
    parallelism: 2,
};

/// Minimum salt length in bytes for Argon2id (ARCHITECTURE section 7.4).
pub const MIN_KDF_SALT_LEN: usize = 16;

// HKDF-SHA256 info labels. None of them uses a salt (ARCHITECTURE section 6).

/// Label for the Wrap Key of a server account, derived from the OPAQUE export key (ADR 0005).
pub const INFO_WRAP: &[u8] = b"betterm/wrap";
/// Label for the RecoveryAuthKey, derived from the Recovery Key (ADR 0006).
pub const INFO_RECOVERY_AUTH: &[u8] = b"betterm/recovery-auth";
/// Label for the Manifest Key, derived from the Vault Key (ADR 0007).
pub const INFO_MANIFEST: &[u8] = b"betterm/manifest";
/// Label for the header MAC key, derived from the Vault Key. The MAC covers the client-visible header fields listed in ADR 0007, Header.
/// Implemented (M1) as the key of `header_mac`. The header encoding that the MAC covers is implemented in betterm-vault (`file.rs`).
pub const INFO_HEADER: &[u8] = b"betterm/header";

// Slot labels. Each header wrap binds its label into its AAD, together with `vault_id` and
// `header_format_version` (ADR 0006, Wraps and their AAD). Implemented (M1, local vault) in betterm-vault (`file.rs`).

/// Slot label of the password wrap.
pub const SLOT_LABEL_PASSWORD: &[u8] = b"password";
/// Slot label of the recovery wrap. A password change does not touch this slot (ADR 0007, Header).
pub const SLOT_LABEL_RECOVERY: &[u8] = b"recovery";

// Recovery Key layout (ADR 0006).

/// Random bytes in a Recovery Key.
pub const RECOVERY_KEY_LEN: usize = 32;
/// Checksum bytes appended to a Recovery Key: the first bytes of SHA-256 of the key.
pub const RECOVERY_CHECKSUM_LEN: usize = 3;
/// Length of the Base32 recovery code, without padding: 35 bytes is 280 bits, which is 56 characters.
pub const RECOVERY_CODE_CHARS: usize = 56;
/// Characters per group in the displayed recovery code.
pub const RECOVERY_CODE_GROUP_CHARS: usize = 4;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::validate_kdf_params;

    #[test]
    fn argon2id_bounds_match_adr_0009() {
        assert_eq!(ARGON2ID_FLOOR_MEMORY_KIB, 65_536);
        assert_eq!(ARGON2ID_FLOOR_ITERATIONS, 3);
        assert_eq!(ARGON2ID_FLOOR_PARALLELISM, 1);
        assert_eq!(ARGON2ID_CEILING_MEMORY_KIB, 1_048_576);
        assert_eq!(ARGON2ID_CEILING_ITERATIONS, 10);
        assert_eq!(ARGON2ID_CEILING_PARALLELISM, 16);
    }

    #[test]
    fn defaults_match_adr_0009_and_sit_inside_the_bounds() {
        assert_eq!(DESKTOP_KDF_DEFAULTS.memory_kib, 131_072);
        assert_eq!(DESKTOP_KDF_DEFAULTS.iterations, 3);
        assert_eq!(DESKTOP_KDF_DEFAULTS.parallelism, 4);
        assert_eq!(MOBILE_KDF_DEFAULTS.memory_kib, 65_536);
        assert_eq!(MOBILE_KDF_DEFAULTS.iterations, 3);
        assert_eq!(MOBILE_KDF_DEFAULTS.parallelism, 2);
        assert_eq!(validate_kdf_params(&DESKTOP_KDF_DEFAULTS), Ok(()));
        assert_eq!(validate_kdf_params(&MOBILE_KDF_DEFAULTS), Ok(()));
    }

    #[test]
    fn opaque_ksf_proposed_value_matches_adr_0009_and_passes_validation() {
        assert_eq!(OPAQUE_KSF_PROPOSED.memory_kib, 65_536);
        assert_eq!(OPAQUE_KSF_PROPOSED.iterations, 3);
        assert_eq!(OPAQUE_KSF_PROPOSED.parallelism, 2);
        assert_eq!(validate_kdf_params(&OPAQUE_KSF_PROPOSED), Ok(()));
    }

    #[test]
    fn hkdf_labels_match_the_architecture_and_are_distinct() {
        assert_eq!(INFO_WRAP, b"betterm/wrap");
        assert_eq!(INFO_RECOVERY_AUTH, b"betterm/recovery-auth");
        assert_eq!(INFO_MANIFEST, b"betterm/manifest");
        assert_eq!(INFO_HEADER, b"betterm/header");
        assert_ne!(INFO_WRAP, INFO_HEADER);
        assert_ne!(INFO_MANIFEST, INFO_HEADER);
        assert_ne!(INFO_RECOVERY_AUTH, INFO_HEADER);
    }

    #[test]
    fn slot_labels_are_distinct() {
        assert_eq!(SLOT_LABEL_PASSWORD, b"password");
        assert_eq!(SLOT_LABEL_RECOVERY, b"recovery");
        assert_ne!(SLOT_LABEL_PASSWORD, SLOT_LABEL_RECOVERY);
    }

    #[test]
    fn recovery_code_has_no_padding_and_fills_whole_groups() {
        let payload_bits = (RECOVERY_KEY_LEN + RECOVERY_CHECKSUM_LEN) * 8;
        assert_eq!(
            payload_bits % 5,
            0,
            "Base32 without padding needs a whole number of characters"
        );
        assert_eq!(payload_bits / 5, RECOVERY_CODE_CHARS);
        assert_eq!(RECOVERY_CODE_CHARS % RECOVERY_CODE_GROUP_CHARS, 0);
        assert_eq!(RECOVERY_CODE_CHARS / RECOVERY_CODE_GROUP_CHARS, 14);
    }

    #[test]
    fn key_len_is_256_bits() {
        assert_eq!(KEY_LEN, 32);
    }
}
