use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;

use crate::kdf::derive_header_mac_key;
use crate::{CryptoError, VaultKey};

/// Computes the header MAC: HMAC-SHA256 under the header MAC key, which is HKDF-SHA256 over the Vault
/// Key with the label `betterm/header` and no salt (ADR 0006, Header counters, key epoch and header MAC).
///
/// `message` is the header encoding. Its byte layout is fixed by ADR 0007 (Header, Open details 28)
/// and is built by the caller. This function does not build it.
///
/// The derived key is zeroized on drop. The HMAC state is zeroized because the `hmac` crate has its
/// `zeroize` feature on (ADR 0008).
///
/// # Errors
///
/// Returns [`CryptoError::KeyDerivation`] if the primitive fails.
pub fn header_mac(vault_key: &VaultKey, message: &[u8]) -> Result<[u8; 32], CryptoError> {
    let mac_key = derive_header_mac_key(vault_key)?;
    let mut mac = keyed_mac(mac_key.as_slice())?;
    mac.update(message);
    let tag = mac.finalize().into_bytes();
    let mut out = [0u8; 32];
    out.copy_from_slice(&tag);
    Ok(out)
}

/// Verifies a header MAC in constant time. The tag must be exactly 32 bytes.
///
/// # Errors
///
/// Returns [`CryptoError::MacMismatch`] if the tag does not match, has the wrong length, or was made
/// under another Vault Key. Returns [`CryptoError::KeyDerivation`] if the primitive fails.
pub fn verify_header_mac(
    vault_key: &VaultKey,
    message: &[u8],
    tag: &[u8],
) -> Result<(), CryptoError> {
    let mac_key = derive_header_mac_key(vault_key)?;
    let mut mac = keyed_mac(mac_key.as_slice())?;
    mac.update(message);
    mac.verify_slice(tag).map_err(|_| CryptoError::MacMismatch)
}

/// Builds an HMAC-SHA256 state under `key`. HMAC accepts keys of any length, so the only error is
/// unreachable in practice, and it still maps to a typed error rather than a panic.
fn keyed_mac(key: &[u8]) -> Result<Hmac<Sha256>, CryptoError> {
    Hmac::<Sha256>::new_from_slice(key).map_err(|_| CryptoError::KeyDerivation)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::SplitMix64;

    fn vault_key(seed: u64) -> VaultKey {
        let mut rng = SplitMix64::new(seed);
        let mut bytes = [0u8; 32];
        rng.fill(&mut bytes);
        VaultKey::from_bytes(bytes)
    }

    #[test]
    fn a_tag_verifies_under_the_key_that_made_it() {
        let key = vault_key(0x11);
        let message = b"vault_id|header_format_version|header_revision|key_epoch";
        let tag = header_mac(&key, message).expect("mac");
        assert_eq!(verify_header_mac(&key, message, &tag), Ok(()));
    }

    #[test]
    fn a_changed_message_fails_verification() {
        let key = vault_key(0x12);
        let tag = header_mac(&key, b"epoch 1").expect("mac");
        assert_eq!(
            verify_header_mac(&key, b"epoch 2", &tag),
            Err(CryptoError::MacMismatch)
        );
    }

    #[test]
    fn a_tag_under_another_vault_key_fails_verification() {
        let key = vault_key(0x13);
        let other = vault_key(0x14);
        let tag = header_mac(&key, b"header").expect("mac");
        assert_eq!(
            verify_header_mac(&other, b"header", &tag),
            Err(CryptoError::MacMismatch)
        );
    }

    #[test]
    fn every_bit_of_the_tag_is_checked() {
        let key = vault_key(0x15);
        let tag = header_mac(&key, b"header").expect("mac");
        for byte in 0..tag.len() {
            for bit in 0..8 {
                let mut tampered = tag;
                tampered[byte] ^= 1 << bit;
                assert_eq!(
                    verify_header_mac(&key, b"header", &tampered),
                    Err(CryptoError::MacMismatch),
                    "bit {bit} of byte {byte}"
                );
            }
        }
    }

    #[test]
    fn a_truncated_or_extended_tag_is_rejected() {
        let key = vault_key(0x16);
        let tag = header_mac(&key, b"header").expect("mac");
        assert_eq!(
            verify_header_mac(&key, b"header", &tag[..31]),
            Err(CryptoError::MacMismatch)
        );
        let mut longer = tag.to_vec();
        longer.push(0);
        assert_eq!(
            verify_header_mac(&key, b"header", &longer),
            Err(CryptoError::MacMismatch)
        );
        assert_eq!(
            verify_header_mac(&key, b"header", &[]),
            Err(CryptoError::MacMismatch)
        );
    }

    #[test]
    fn the_empty_message_has_a_well_defined_tag() {
        let key = vault_key(0x17);
        let tag = header_mac(&key, b"").expect("mac");
        assert_eq!(verify_header_mac(&key, b"", &tag), Ok(()));
        assert_ne!(tag, [0u8; 32]);
    }
}
