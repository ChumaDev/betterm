use zeroize::Zeroizing;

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
/// Returns [`CryptoError::NotImplemented`] until milestone M1.
pub fn seal(key: &VaultKey, aad: &[u8], plaintext: &[u8]) -> Result<Sealed, CryptoError> {
    // M1: not implemented. Draw a 24-byte nonce with getrandom, then encrypt with AAD.
    let _ = (key, aad, plaintext);
    Err(CryptoError::NotImplemented)
}

/// Decrypts and authenticates `sealed` under the Vault Key.
///
/// The returned buffer is zeroized on drop.
///
/// # Errors
///
/// Returns [`CryptoError::NotImplemented`] until milestone M1.
pub fn open(
    key: &VaultKey,
    aad: &[u8],
    sealed: &Sealed,
) -> Result<Zeroizing<Vec<u8>>, CryptoError> {
    // M1: not implemented. Verify the tag over AAD before returning any plaintext.
    let _ = (key, aad, sealed);
    Err(CryptoError::NotImplemented)
}
