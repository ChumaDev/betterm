//! The Recovery Key and its displayed code (ADR 0006, Recovery Key and code).
//!
//! The code is the 32-byte Recovery Key followed by 3 checksum bytes, the first 3 bytes of SHA-256 of
//! the key. The 35 bytes are 280 bits, which RFC 4648 Base32 (no padding) writes as exactly 56
//! characters. The characters are grouped in 14 groups of 4, separated by hyphens.

use betterm_secret::SecretString;
use sha2::{Digest, Sha256};
use zeroize::{Zeroize, Zeroizing};

use crate::constants::{
    KEY_LEN, RECOVERY_CHECKSUM_LEN, RECOVERY_CODE_CHARS, RECOVERY_CODE_GROUP_CHARS,
};
use crate::{CryptoError, RecoveryKey};

/// Bytes in the Recovery Key plus its checksum: 35.
const PAYLOAD_LEN: usize = KEY_LEN + RECOVERY_CHECKSUM_LEN;

/// RFC 4648 Base32 alphabet: A to Z are values 0 to 25, 2 to 7 are values 26 to 31.
const ALPHABET: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";

/// The separator between groups in the displayed code.
const GROUP_SEPARATOR: char = '-';

/// Generates a new Recovery Key from the OS random source (ADR 0006).
///
/// # Errors
///
/// Returns [`CryptoError::RandomSource`] if the OS random source fails.
pub fn generate_recovery_key() -> Result<RecoveryKey, CryptoError> {
    let mut bytes = [0u8; KEY_LEN];
    getrandom::fill(&mut bytes).map_err(|_| CryptoError::RandomSource)?;
    let key = RecoveryKey::from_bytes(bytes);
    bytes.zeroize();
    Ok(key)
}

/// Encodes a Recovery Key as the displayed code: 14 groups of 4 Base32 characters separated by hyphens.
///
/// The code is secret, so it is returned as a [`SecretString`]. It redacts in `Debug`.
#[must_use]
pub fn encode_recovery_key(key: &RecoveryKey) -> SecretString {
    let payload = payload(key.expose_bytes());
    let mut chars = Zeroizing::new([0u8; RECOVERY_CODE_CHARS]);
    base32_encode(&payload, &mut chars);

    let groups = RECOVERY_CODE_CHARS / RECOVERY_CODE_GROUP_CHARS;
    let mut text = String::with_capacity(RECOVERY_CODE_CHARS + groups - 1);
    for (index, group) in chars.chunks(RECOVERY_CODE_GROUP_CHARS).enumerate() {
        if index > 0 {
            text.push(GROUP_SEPARATOR);
        }
        for &character in group {
            text.push(char::from(character));
        }
    }
    SecretString::new(text)
}

/// Decodes a displayed code back into a Recovery Key.
///
/// Input is case-insensitive. Hyphens and spaces are ignored, so the grouping may be typed with or
/// without hyphens (ADR 0006, open detail 1). Checks run in this order: the length of the
/// significant characters, then the alphabet, then the checksum.
///
/// # Errors
///
/// Returns [`CryptoError::RecoveryCodeLength`] when the code does not have 56 significant characters,
/// [`CryptoError::RecoveryCodeCharacter`] for a character outside the alphabet, and
/// [`CryptoError::RecoveryCodeChecksum`] when the checksum does not match the key.
pub fn decode_recovery_key(code: &SecretString) -> Result<RecoveryKey, CryptoError> {
    let text = code.expose_secret();
    let significant = text.chars().filter(|&c| !is_separator(c)).count();
    if significant != RECOVERY_CODE_CHARS {
        return Err(CryptoError::RecoveryCodeLength);
    }

    let mut payload = Zeroizing::new([0u8; PAYLOAD_LEN]);
    base32_decode(text, &mut payload)?;

    let mut key = [0u8; KEY_LEN];
    key.copy_from_slice(&payload[..KEY_LEN]);
    let expected = checksum(&key);
    if !constant_time_eq(&expected, &payload[KEY_LEN..]) {
        key.zeroize();
        return Err(CryptoError::RecoveryCodeChecksum);
    }

    let recovery = RecoveryKey::from_bytes(key);
    key.zeroize();
    Ok(recovery)
}

/// The 35-byte payload: the Recovery Key followed by its checksum.
fn payload(key: &[u8; KEY_LEN]) -> Zeroizing<[u8; PAYLOAD_LEN]> {
    let mut out = Zeroizing::new([0u8; PAYLOAD_LEN]);
    out[..KEY_LEN].copy_from_slice(key);
    out[KEY_LEN..].copy_from_slice(&checksum(key));
    out
}

/// The checksum: the first 3 bytes of SHA-256 of the key (ADR 0006).
fn checksum(key: &[u8; KEY_LEN]) -> [u8; RECOVERY_CHECKSUM_LEN] {
    let digest = Sha256::digest(key);
    let mut out = [0u8; RECOVERY_CHECKSUM_LEN];
    out.copy_from_slice(&digest[..RECOVERY_CHECKSUM_LEN]);
    out
}

/// Writes the Base32 characters of a 35-byte payload. The 280 bits fill exactly 56 characters, so no
/// padding is needed.
fn base32_encode(payload: &[u8; PAYLOAD_LEN], output: &mut [u8; RECOVERY_CODE_CHARS]) {
    let mut buffer: u32 = 0;
    let mut bits: u32 = 0;
    let mut next = 0;
    for &byte in payload {
        buffer = (buffer << 8) | u32::from(byte);
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            output[next] = ALPHABET[((buffer >> bits) & 0x1f) as usize];
            next += 1;
        }
    }
    buffer.zeroize();
    debug_assert_eq!(bits, 0, "280 bits leave no remainder");
    debug_assert_eq!(next, RECOVERY_CODE_CHARS);
}

/// Reads the significant characters of `text` into a 35-byte payload. The caller has already checked
/// the character count.
fn base32_decode(text: &str, payload: &mut [u8; PAYLOAD_LEN]) -> Result<(), CryptoError> {
    let mut buffer: u32 = 0;
    let mut bits: u32 = 0;
    let mut next = 0;
    for character in text.chars().filter(|&c| !is_separator(c)) {
        let value = base32_value(character).ok_or(CryptoError::RecoveryCodeCharacter)?;
        buffer = (buffer << 5) | u32::from(value);
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            let slot = payload
                .get_mut(next)
                .ok_or(CryptoError::RecoveryCodeLength)?;
            *slot = ((buffer >> bits) & 0xff) as u8;
            next += 1;
        }
    }
    buffer.zeroize();
    Ok(())
}

/// Maps one character to its 5-bit value: A to Z are 0 to 25, and 2 to 7 are 26 to 31, as in the
/// Base32 alphabet. Input is case-insensitive. Anything else is None.
fn base32_value(character: char) -> Option<u8> {
    match character.to_ascii_uppercase() {
        upper @ 'A'..='Z' => Some(u8::try_from(u32::from(upper) - u32::from('A')).ok()?),
        upper @ '2'..='7' => Some(u8::try_from(u32::from(upper) - u32::from('2') + 26).ok()?),
        _ => None,
    }
}

fn is_separator(character: char) -> bool {
    character == GROUP_SEPARATOR || character == ' '
}

/// Compares two byte slices without an early exit on the first difference.
fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    let mut difference = 0u8;
    for (a, b) in left.iter().zip(right) {
        difference |= a ^ b;
    }
    difference == 0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::SplitMix64;

    fn key_from_seed(seed: u64) -> RecoveryKey {
        let mut rng = SplitMix64::new(seed);
        let mut bytes = [0u8; KEY_LEN];
        rng.fill(&mut bytes);
        RecoveryKey::from_bytes(bytes)
    }

    fn code_text(key: &RecoveryKey) -> String {
        encode_recovery_key(key).expose_secret().to_owned()
    }

    /// An independent bit-level Base32 encoder, written from the Base32 rules (no padding): bits are read
    /// most-significant first and grouped into 5-bit symbols. It checks the chunked encoder above.
    fn reference_code(key: &[u8; KEY_LEN]) -> String {
        let mut payload = Vec::with_capacity(PAYLOAD_LEN);
        payload.extend_from_slice(key);
        payload.extend_from_slice(&Sha256::digest(key)[..RECOVERY_CHECKSUM_LEN]);
        let bits: Vec<u8> = payload
            .iter()
            .flat_map(|byte| (0..8).rev().map(move |shift| (byte >> shift) & 1))
            .collect();
        let symbols: String = bits
            .chunks(5)
            .map(|group| {
                let value = group
                    .iter()
                    .fold(0usize, |acc, &bit| (acc << 1) | usize::from(bit));
                char::from(ALPHABET[value])
            })
            .collect();
        let groups: Vec<&str> = symbols
            .as_bytes()
            .chunks(4)
            .map(|chunk| std::str::from_utf8(chunk).expect("ASCII"))
            .collect();
        groups.join("-")
    }

    #[test]
    fn the_code_has_56_characters_in_14_groups_of_4() {
        let code = code_text(&key_from_seed(0x21));
        assert_eq!(code.len(), RECOVERY_CODE_CHARS + 13);
        let groups: Vec<&str> = code.split(GROUP_SEPARATOR).collect();
        assert_eq!(groups.len(), 14);
        for group in groups {
            assert_eq!(group.len(), 4, "{group}");
            assert!(group.bytes().all(|b| ALPHABET.contains(&b)), "{group}");
        }
    }

    #[test]
    fn the_encoder_matches_a_bit_level_reference() {
        for seed in 0..16u64 {
            let key = key_from_seed(0x3000 + seed);
            let expected = reference_code(key.expose_bytes());
            assert_eq!(code_text(&key), expected, "seed {seed}");
        }
    }

    #[test]
    fn the_checksum_is_the_first_three_bytes_of_sha256_of_the_key() {
        let key = key_from_seed(0x22);
        let payload = payload(key.expose_bytes());
        let digest = Sha256::digest(key.expose_bytes());
        assert_eq!(&payload[KEY_LEN..], &digest[..RECOVERY_CHECKSUM_LEN]);
    }

    #[test]
    fn encoding_all_zero_and_all_one_keys_uses_the_alphabet_ends() {
        // Derived from the 5-bit reading of the RFC 4648 alphabet, not from a published vector. An all-zero
        // payload reads as symbol 0 (A). The checksum bytes are not zero, so the tail differs.
        let zero = RecoveryKey::from_bytes([0u8; KEY_LEN]);
        let text = code_text(&zero);
        assert!(text.starts_with("AAAA-AAAA-"));
        let ones = RecoveryKey::from_bytes([0xffu8; KEY_LEN]);
        let text = code_text(&ones);
        assert!(text.starts_with("7777-7777-"));
    }

    #[test]
    fn generated_keys_round_trip_through_the_code() {
        let key = generate_recovery_key().expect("random source");
        let code = encode_recovery_key(&key);
        let decoded = decode_recovery_key(&code).expect("decode");
        assert_eq!(decoded.expose_bytes(), key.expose_bytes());
    }

    #[test]
    fn encode_then_decode_round_trips_for_256_random_keys() {
        // Fixed seed: the same 256 keys are checked every run.
        let mut rng = SplitMix64::new(0x7E57_0023);
        for case in 0..256 {
            let mut bytes = [0u8; KEY_LEN];
            rng.fill(&mut bytes);
            let key = RecoveryKey::from_bytes(bytes);
            let code = encode_recovery_key(&key);
            let decoded = decode_recovery_key(&code).expect("decode");
            assert_eq!(decoded.expose_bytes(), &bytes, "case {case}");
        }
    }

    #[test]
    fn decode_accepts_no_hyphens_lower_case_and_spaces() {
        let key = key_from_seed(0x24);
        let canonical = code_text(&key);
        let variants = [
            canonical.replace('-', ""),
            canonical.to_lowercase(),
            canonical.replace('-', " "),
            canonical.replace('-', "").to_ascii_lowercase(),
        ];
        for variant in variants {
            let decoded = decode_recovery_key(&SecretString::new(variant)).expect("decode");
            assert_eq!(decoded.expose_bytes(), key.expose_bytes());
        }
    }

    #[test]
    fn decode_rejects_a_wrong_length_with_its_own_error() {
        let key = key_from_seed(0x25);
        let canonical = code_text(&key).replace('-', "");
        let too_short = canonical[..canonical.len() - 1].to_owned();
        let too_long = format!("{canonical}A");
        assert_eq!(
            decode_recovery_key(&SecretString::new(too_short)).err(),
            Some(CryptoError::RecoveryCodeLength)
        );
        assert_eq!(
            decode_recovery_key(&SecretString::new(too_long)).err(),
            Some(CryptoError::RecoveryCodeLength)
        );
        assert_eq!(
            decode_recovery_key(&SecretString::new(String::new())).err(),
            Some(CryptoError::RecoveryCodeLength)
        );
    }

    #[test]
    fn decode_rejects_characters_outside_the_alphabet() {
        // 0, 1, 8 and 9 are not in RFC 4648 Base32. Punctuation and non-ASCII are not either.
        let key = key_from_seed(0x26);
        let canonical = code_text(&key).replace('-', "");
        for bad in ['0', '1', '8', '9', '!', 'é'] {
            let mut tampered: Vec<char> = canonical.chars().collect();
            tampered[10] = bad;
            let text: String = tampered.into_iter().collect();
            assert_eq!(
                decode_recovery_key(&SecretString::new(text)).err(),
                Some(CryptoError::RecoveryCodeCharacter),
                "{bad:?}"
            );
        }
    }

    #[test]
    fn a_bad_checksum_is_rejected_with_its_own_error() {
        // Changing the last character always changes the final checksum bits.
        let key = key_from_seed(0x27);
        let canonical = code_text(&key).replace('-', "");
        let last = canonical.chars().last().expect("56 characters");
        let replacement = if last == 'A' { 'B' } else { 'A' };
        let mut tampered = canonical[..canonical.len() - 1].to_owned();
        tampered.push(replacement);
        assert_eq!(
            decode_recovery_key(&SecretString::new(tampered)).err(),
            Some(CryptoError::RecoveryCodeChecksum)
        );
    }

    #[test]
    fn every_single_character_substitution_in_the_key_is_caught() {
        // A key-part change is caught by the 24-bit checksum. For this fixed key, the test checks every
        // position against every other alphabet symbol. The checksum misses any one substitution with
        // probability about 2^-24, so this run is an empirical check, not a proof.
        let key = key_from_seed(0x28);
        let canonical: Vec<char> = code_text(&key).replace('-', "").chars().collect();
        for position in 0..RECOVERY_CODE_CHARS {
            for &symbol in ALPHABET.iter() {
                let replacement = char::from(symbol);
                if replacement == canonical[position] {
                    continue;
                }
                let mut tampered = canonical.clone();
                tampered[position] = replacement;
                let text: String = tampered.into_iter().collect();
                assert_eq!(
                    decode_recovery_key(&SecretString::new(text)).err(),
                    Some(CryptoError::RecoveryCodeChecksum),
                    "position {position} symbol {replacement}"
                );
            }
        }
    }

    #[test]
    fn the_secret_code_redacts_in_debug() {
        let code = encode_recovery_key(&key_from_seed(0x29));
        assert_eq!(format!("{code:?}"), "[redacted]");
    }

    #[test]
    fn the_code_has_no_padding_characters() {
        let code = code_text(&key_from_seed(0x2a));
        assert!(!code.contains('='));
    }
}
