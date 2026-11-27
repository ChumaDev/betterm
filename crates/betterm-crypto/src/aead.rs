use betterm_secret::SecretBytes;
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{Key, XChaCha20Poly1305, XNonce};

use crate::{CryptoError, VaultKey};

/// Length in bytes of an XChaCha20-Poly1305 nonce.
pub const NONCE_LEN: usize = 24;

/// Output of [`seal`]: a fresh random nonce and the ciphertext with its
/// authentication tag appended. Neither field is secret.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Sealed {
    /// Random 24-byte nonce, unique per seal.
    pub nonce: [u8; NONCE_LEN],
    /// Ciphertext followed by the 16-byte Poly1305 tag.
    pub ciphertext: Vec<u8>,
}

/// Encrypts `plaintext` under the Vault Key with XChaCha20-Poly1305.
///
/// `aad` binds the ciphertext to its context. For a record the caller builds
/// `vault_id || key_epoch || envelope_version || record_id || revision`, with
/// every integer big-endian (ADR 0007, Encoding and Record format).
/// The nonce is drawn fresh from the OS random source for every call.
///
/// # Errors
///
/// Returns [`CryptoError::RandomSource`] if the OS random source fails, or
/// [`CryptoError::Encryption`] if the primitive rejects the input length.
pub fn seal(key: &VaultKey, aad: &[u8], plaintext: &[u8]) -> Result<Sealed, CryptoError> {
    let mut nonce = [0u8; NONCE_LEN];
    getrandom::fill(&mut nonce).map_err(|_| CryptoError::RandomSource)?;
    seal_with_nonce(key, nonce, aad, plaintext)
}

/// Encrypts with a caller-supplied nonce. It is private on purpose: the public API draws every nonce
/// itself, so a nonce is never reused by a caller. The known-answer tests reach this function through
/// `pub(crate)` visibility inside this crate only.
pub(crate) fn seal_with_nonce(
    key: &VaultKey,
    nonce: [u8; NONCE_LEN],
    aad: &[u8],
    plaintext: &[u8],
) -> Result<Sealed, CryptoError> {
    let cipher = cipher_for(key);
    let ciphertext = cipher
        .encrypt(
            &XNonce::from(nonce),
            Payload {
                msg: plaintext,
                aad,
            },
        )
        .map_err(|_| CryptoError::Encryption)?;
    Ok(Sealed { nonce, ciphertext })
}

/// Decrypts and authenticates `sealed` under the Vault Key.
///
/// The tag is verified over the AAD and the ciphertext before any plaintext is returned.
/// The returned buffer is a [`SecretBytes`], which zeroizes on drop.
///
/// # Errors
///
/// Returns [`CryptoError::Decryption`] for a wrong key, wrong AAD, a flipped bit, a
/// truncated ciphertext, or a tag that does not verify. The failures share one error on purpose.
pub fn open(key: &VaultKey, aad: &[u8], sealed: &Sealed) -> Result<SecretBytes, CryptoError> {
    let cipher = cipher_for(key);
    let plaintext = cipher
        .decrypt(
            &XNonce::from(sealed.nonce),
            Payload {
                msg: &sealed.ciphertext,
                aad,
            },
        )
        .map_err(|_| CryptoError::Decryption)?;
    Ok(SecretBytes::new(plaintext))
}

/// Builds the XChaCha20-Poly1305 cipher for a Vault Key. Only the XChaCha variant is used (ADR 0007).
fn cipher_for(key: &VaultKey) -> XChaCha20Poly1305 {
    XChaCha20Poly1305::new(&Key::from(*key.expose_bytes()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::SplitMix64;

    fn key_from(rng: &mut SplitMix64) -> VaultKey {
        let mut bytes = [0u8; 32];
        rng.fill(&mut bytes);
        VaultKey::from_bytes(bytes)
    }

    #[test]
    fn seal_then_open_recovers_the_plaintext() {
        let mut rng = SplitMix64::new(0x0001);
        let key = key_from(&mut rng);
        let sealed = seal(&key, b"aad", b"hello vault").expect("seal");
        let opened = open(&key, b"aad", &sealed).expect("open");
        assert_eq!(opened.expose_secret(), b"hello vault");
    }

    #[test]
    fn round_trip_holds_for_256_random_messages_and_aads() {
        // Fixed seed: the same 256 cases run every time.
        let mut rng = SplitMix64::new(0x5EA1_0002);
        for case in 0..256 {
            let key = key_from(&mut rng);
            let mut plaintext = vec![0u8; rng.below(257)];
            rng.fill(&mut plaintext);
            let mut aad = vec![0u8; rng.below(33)];
            rng.fill(&mut aad);
            let sealed = seal(&key, &aad, &plaintext).expect("seal");
            assert_eq!(sealed.ciphertext.len(), plaintext.len() + 16, "case {case}");
            let opened = open(&key, &aad, &sealed).expect("open");
            assert_eq!(opened.expose_secret(), plaintext.as_slice(), "case {case}");
        }
    }

    #[test]
    fn flipping_any_single_bit_of_the_ciphertext_makes_open_fail() {
        // Covers every bit of the ciphertext and the tag, one bit at a time.
        let mut rng = SplitMix64::new(0x0B17_0003);
        let key = key_from(&mut rng);
        let mut plaintext = [0u8; 33];
        rng.fill(&mut plaintext);
        let sealed = seal(&key, b"record aad", &plaintext).expect("seal");
        assert_eq!(sealed.ciphertext.len(), 33 + 16);
        for byte in 0..sealed.ciphertext.len() {
            for bit in 0..8 {
                let mut tampered = sealed.clone();
                tampered.ciphertext[byte] ^= 1 << bit;
                assert_eq!(
                    open(&key, b"record aad", &tampered).err(),
                    Some(CryptoError::Decryption),
                    "bit {bit} of byte {byte}"
                );
            }
        }
    }

    #[test]
    fn flipping_any_single_bit_of_the_nonce_makes_open_fail() {
        let mut rng = SplitMix64::new(0x0B17_0004);
        let key = key_from(&mut rng);
        let sealed = seal(&key, b"aad", b"nonce is authenticated by the cipher").expect("seal");
        for byte in 0..NONCE_LEN {
            for bit in 0..8 {
                let mut tampered = sealed.clone();
                tampered.nonce[byte] ^= 1 << bit;
                assert!(
                    open(&key, b"aad", &tampered).is_err(),
                    "bit {bit} of byte {byte}"
                );
            }
        }
    }

    #[test]
    fn wrong_aad_wrong_key_and_truncation_all_fail() {
        let mut rng = SplitMix64::new(0x0BAD_0005);
        let key = key_from(&mut rng);
        let other = key_from(&mut rng);
        let sealed = seal(&key, b"right", b"payload").expect("seal");
        assert_eq!(
            open(&key, b"wrong", &sealed).err(),
            Some(CryptoError::Decryption)
        );
        assert_eq!(
            open(&other, b"right", &sealed).err(),
            Some(CryptoError::Decryption)
        );
        let mut short = sealed.clone();
        short.ciphertext.pop();
        assert_eq!(
            open(&key, b"right", &short).err(),
            Some(CryptoError::Decryption)
        );
        let mut tag_only = sealed.clone();
        tag_only.ciphertext.truncate(15);
        assert_eq!(
            open(&key, b"right", &tag_only).err(),
            Some(CryptoError::Decryption)
        );
    }

    #[test]
    fn the_same_plaintext_sealed_twice_gets_different_nonces() {
        let mut rng = SplitMix64::new(0x0017_0006);
        let key = key_from(&mut rng);
        let first = seal(&key, b"aad", b"same plaintext").expect("seal");
        let second = seal(&key, b"aad", b"same plaintext").expect("seal");
        assert_ne!(first.nonce, second.nonce);
        assert_ne!(first.ciphertext, second.ciphertext);
    }

    #[test]
    fn open_returns_secret_bytes_that_redact_in_debug() {
        let mut rng = SplitMix64::new(0x0D0E_0007);
        let key = key_from(&mut rng);
        let sealed = seal(&key, b"", b"secret").expect("seal");
        let opened = open(&key, b"", &sealed).expect("open");
        assert_eq!(format!("{opened:?}"), "[redacted]");
    }
}
