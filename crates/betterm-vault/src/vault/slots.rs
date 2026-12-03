//! Wrapping and unwrapping the Vault Key in a header slot, and the MAC error mapping (ADR 0006).

use super::*;

/// Builds the key for a wrap. `seal` and `open` take a `VaultKey`, and a wrap uses the same cipher under
/// the WrapKey or RecoveryKey bytes. The bytes move into a `VaultKey` for the call, and that value
/// zeroizes on drop. The crypto crate should expose the AEAD over a generic key (see the report).
pub(super) fn slot_key(bytes: &[u8; KEY_LEN]) -> VaultKey {
    VaultKey::from_bytes(*bytes)
}

/// Wraps the Vault Key for one slot: `nonce || ciphertext`, 72 bytes (ADR 0006, Wraps and their AAD).
pub(super) fn wrap_slot(
    key: &[u8; KEY_LEN],
    label: &[u8],
    header: &HeaderState,
    vault_key: &VaultKey,
) -> Result<Vec<u8>, VaultError> {
    let aad = slot_aad(&header.vault_id, label);
    let sealed = aead_seal(&slot_key(key), &aad, vault_key.expose_bytes())?;
    let mut wrap = Vec::with_capacity(WRAP_LEN);
    wrap.extend_from_slice(&sealed.nonce);
    wrap.extend_from_slice(&sealed.ciphertext);
    Ok(wrap)
}

/// Unwraps the Vault Key from one slot. Any failure is a decryption failure: a wrong key, a changed
/// byte, or a changed AAD (vault id or format version) look the same to the caller.
pub(super) fn unwrap_slot(
    key: &[u8; KEY_LEN],
    label: &[u8],
    header: &HeaderState,
    wrap: &[u8],
) -> Result<VaultKey, CryptoError> {
    let (nonce_bytes, ciphertext) = wrap
        .split_at_checked(NONCE_LEN)
        .ok_or(CryptoError::Decryption)?;
    let mut nonce = [0u8; NONCE_LEN];
    nonce.copy_from_slice(nonce_bytes);
    let sealed = Sealed {
        nonce,
        ciphertext: ciphertext.to_vec(),
    };
    let aad = slot_aad(&header.vault_id, label);
    let plaintext = aead_open(&slot_key(key), &aad, &sealed)?;
    let mut raw: [u8; KEY_LEN] = plaintext
        .expose_secret()
        .try_into()
        .map_err(|_| CryptoError::Decryption)?;
    let vault_key = VaultKey::from_bytes(raw);
    raw.zeroize();
    Ok(vault_key)
}

pub(super) fn mac_error(error: CryptoError) -> VaultError {
    match error {
        CryptoError::MacMismatch => VaultError::Integrity,
        other => VaultError::Crypto(other),
    }
}

/// Sets the header MAC for a file that holds `record_count` records (ADR 0011, D2). Every write of a file runs this
/// first, so the MAC always matches the count it is written with.
pub(super) fn seal_header(
    vault_key: &VaultKey,
    header: &mut HeaderState,
    record_count: usize,
) -> Result<(), VaultError> {
    header.mac = header_mac(vault_key, &header.message(record_count)?)?;
    Ok(())
}

/// Verifies the header MAC of a file that holds `record_count` records (ADR 0011, D2).
pub(super) fn verify_header(
    vault_key: &VaultKey,
    header: &HeaderState,
    record_count: usize,
) -> Result<(), VaultError> {
    verify_header_mac(vault_key, &header.message(record_count)?, &header.mac).map_err(mac_error)
}
