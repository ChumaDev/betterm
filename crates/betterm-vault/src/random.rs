//! Random bytes from the OS source, for identifiers, the salt and the Vault Key.
//!
//! Identifiers and the salt are not secret. The Vault Key is: its stack copy is zeroized here, and the
//! [`VaultKey`] newtype zeroizes its own bytes on drop (CLAUDE.md rule 4).

use betterm_crypto::constants::KEY_LEN;
use betterm_crypto::{CryptoError, VaultKey};
use zeroize::Zeroize;

use crate::VaultError;

/// Fills an array from the OS random source.
pub(crate) fn random_array<const N: usize>() -> Result<[u8; N], VaultError> {
    let mut out = [0u8; N];
    getrandom::fill(&mut out).map_err(|_| VaultError::Crypto(CryptoError::RandomSource))?;
    Ok(out)
}

/// Draws a new random Vault Key.
pub(crate) fn new_vault_key() -> Result<VaultKey, VaultError> {
    let mut bytes = [0u8; KEY_LEN];
    let drawn = getrandom::fill(&mut bytes);
    let key = VaultKey::from_bytes(bytes);
    bytes.zeroize();
    drawn.map_err(|_| VaultError::Crypto(CryptoError::RandomSource))?;
    Ok(key)
}
