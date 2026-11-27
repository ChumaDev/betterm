//! Known-answer tests for every primitive in this crate (CLAUDE.md rule 3, ADR 0005 to ADR 0008).
//!
//! The hex strings below were copied from the RFC and draft text on disk by a script, not typed from memory.
//! The script checked each length against the size that the RFC states.
//!
//! Sources:
//!   - RFC 9106, section 5.3: Argon2id, version 0x13, the test vector with a secret and associated data.
//!   - RFC 5869, appendix A.1: HKDF-SHA256, test case 1.
//!   - draft-irtf-cfrg-xchacha-03, appendix A.3.1: AEAD_XCHACHA20_POLY1305.
//!
//! RFC 4231 (HMAC-SHA256 test cases) and RFC 4648 (Base32) are not on disk. This module does not use
//! them. The HMAC-SHA256 check uses the RFC 5869 PRK, which is HMAC-SHA256(salt, IKM) by definition
//! (RFC 5869, section 2.2). The Base32 encoder is checked against an independent bit-level reference in
//! `recovery.rs`.
//!
//! Everything in this file is test-only. The unvalidated Argon2id call below exists only here.

use argon2::{Algorithm, Argon2, AssociatedData, ParamsBuilder, Version};
use betterm_secret::{SecretBytes, SecretString};
use hkdf::Hkdf;
use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;

use crate::aead::{NONCE_LEN, Sealed, open, seal_with_nonce};
use crate::constants::{KEY_LEN, OPAQUE_KSF_PROPOSED};
use crate::kdf::{
    derive_account_wrap_key, derive_folder_wrap_key, derive_manifest_key, derive_recovery_auth_key,
    hkdf_sha256,
};
use crate::testing::hex;
use crate::{RecoveryKey, VaultKey, header_mac};

// RFC 9106, section 5.3: Argon2id version 0x13. Memory 32 KiB, 3 passes, 4 lanes, 32-byte tag.
const RFC9106_PASSWORD: &str = "0101010101010101010101010101010101010101010101010101010101010101";
const RFC9106_SALT: &str = "02020202020202020202020202020202";
const RFC9106_SECRET: &str = "0303030303030303";
const RFC9106_AD: &str = "040404040404040404040404";
const RFC9106_TAG: &str = "0d640df58d78766c08c037a34a8b53c9d01ef0452d75b65eb52520e96b01e659";

// RFC 5869, appendix A.1: HKDF-SHA256, test case 1.
const RFC5869_IKM: &str = "0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b";
const RFC5869_SALT: &str = "000102030405060708090a0b0c";
const RFC5869_INFO: &str = "f0f1f2f3f4f5f6f7f8f9";
const RFC5869_PRK: &str = "077709362c2e32df0ddc3f0dc47bba6390b6c73bb50f9c3122ec844ad7c2b3e5";
const RFC5869_OKM: &str =
    "3cb25f25faacd57a90434f64d0362f2a2d2d0a90cf1a5a4c5db02d56ecc4c5bf34007208d5b887185865";

// draft-irtf-cfrg-xchacha-03, appendix A.3.1: AEAD_XCHACHA20_POLY1305. The IV is the 24-byte nonce.
const XCHACHA_PLAINTEXT: &str = "4c616469657320616e642047656e746c656d656e206f662074686520636c617373206f66202739393a204966204920636f756c64206f6666657220796f75206f6e6c79206f6e652074697020666f7220746865206675747572652c2073756e73637265656e20776f756c642062652069742e";
const XCHACHA_AAD: &str = "50515253c0c1c2c3c4c5c6c7";
const XCHACHA_KEY: &str = "808182838485868788898a8b8c8d8e8f909192939495969798999a9b9c9d9e9f";
const XCHACHA_IV: &str = "404142434445464748494a4b4c4d4e4f5051525354555657";
const XCHACHA_CIPHERTEXT: &str = "bd6d179d3e83d43b9576579493c0e939572a1700252bfaccbed2902c21396cbb731c7f1b0b4aa6440bf3a82f4eda7e39ae64c6708c54c216cb96b72e1213b4522f8c9ba40db5d945b11b69b982c1bb9e3f3fac2bc369488f76b2383565d3fff921f9664c97637da9768812f615c68b13b52e";
const XCHACHA_TAG: &str = "c0875924c1c7987947deafd8780acf49";

/// Argon2id, version 0x13, with a secret and associated data, and no parameter check.
///
/// Test builds only. This is the one route to the argon2 crate that skips `validate_kdf_params`. The RFC 9106
/// vector uses 32 KiB, which is below the production floor (CLAUDE.md rule 14). Production code never calls it.
#[allow(clippy::too_many_arguments)]
fn argon2id_unvalidated(
    password: &[u8],
    salt: &[u8],
    secret: &[u8],
    associated: &[u8],
    memory_kib: u32,
    iterations: u32,
    parallelism: u32,
    output_len: usize,
) -> Vec<u8> {
    let params = ParamsBuilder::new()
        .m_cost(memory_kib)
        .t_cost(iterations)
        .p_cost(parallelism)
        .output_len(output_len)
        .data(AssociatedData::new(associated).expect("associated data fits"))
        .build()
        .expect("parameters");
    let context = Argon2::new_with_secret(secret, Algorithm::Argon2id, Version::V0x13, params)
        .expect("context");
    let mut out = vec![0u8; output_len];
    context
        .hash_password_into(password, salt, &mut out)
        .expect("hash");
    out
}

/// Decodes a hex constant into a fixed-size array.
fn array<const N: usize>(text: &str) -> [u8; N] {
    hex(text).try_into().expect("vector length")
}

/// HKDF-SHA256 with no salt, straight from the hkdf crate. It checks the labelled helpers against an
/// independent call.
fn raw_hkdf_no_salt(ikm: &[u8], info: &[u8]) -> [u8; KEY_LEN] {
    let hkdf = Hkdf::<Sha256>::new(None, ikm);
    let mut out = [0u8; KEY_LEN];
    hkdf.expand(info, &mut out).expect("expand");
    out
}

#[test]
fn argon2id_rfc9106_section_5_3_tag_matches() {
    let tag = argon2id_unvalidated(
        &hex(RFC9106_PASSWORD),
        &hex(RFC9106_SALT),
        &hex(RFC9106_SECRET),
        &hex(RFC9106_AD),
        32,
        3,
        4,
        32,
    );
    assert_eq!(tag, hex(RFC9106_TAG));
}

#[test]
fn folder_wrap_key_runs_argon2id_with_the_validated_parameters() {
    // The production path adds validation and the salt check, then runs Argon2id with the same parameters.
    // Its output must equal a direct call with those parameters. OPAQUE_KSF_PROPOSED is 64 MiB, 3 passes,
    // 2 lanes, which passes the floor.
    let password = SecretString::new("correct horse battery staple".to_owned());
    let salt = [0x02u8; 16];
    let params = OPAQUE_KSF_PROPOSED;
    let direct = argon2id_unvalidated(
        password.expose_secret().as_bytes(),
        &salt,
        &[],
        &[],
        params.memory_kib,
        params.iterations,
        params.parallelism,
        KEY_LEN,
    );
    let wrapped = derive_folder_wrap_key(&password, &salt, &params).expect("derive");
    assert_eq!(wrapped.expose_bytes().as_slice(), direct.as_slice());
}

#[test]
fn hkdf_sha256_rfc5869_case1_extract_gives_the_prk() {
    // RFC 5869, appendix A.1: PRK = HKDF-Extract(salt, IKM) with SHA-256.
    let (prk, _) = Hkdf::<Sha256>::extract(Some(&hex(RFC5869_SALT)), &hex(RFC5869_IKM));
    assert_eq!(prk.as_slice(), hex(RFC5869_PRK).as_slice());
}

#[test]
fn hkdf_sha256_rfc5869_case1_expand_gives_the_okm() {
    // RFC 5869, appendix A.1: OKM = HKDF-Expand(PRK, info, 42). The call goes through this crate's
    // extract-and-expand helper, which is the code path the labelled helpers use.
    let mut okm = [0u8; 42];
    hkdf_sha256(
        Some(&hex(RFC5869_SALT)),
        &hex(RFC5869_IKM),
        &hex(RFC5869_INFO),
        &mut okm,
    )
    .expect("expand");
    assert_eq!(okm.as_slice(), hex(RFC5869_OKM).as_slice());
}

#[test]
fn hmac_sha256_known_answer_from_the_rfc5869_prk() {
    // RFC 5869, section 2.2: PRK = HMAC-Hash(salt, IKM). With SHA-256, this checks HMAC-SHA256 directly
    // against the RFC 5869 test case.
    let mut mac = Hmac::<Sha256>::new_from_slice(&hex(RFC5869_SALT)).expect("key");
    mac.update(&hex(RFC5869_IKM));
    let tag = mac.finalize().into_bytes();
    assert_eq!(tag.as_slice(), hex(RFC5869_PRK).as_slice());
}

#[test]
fn labelled_hkdf_helpers_use_no_salt_and_the_exact_betterm_labels() {
    let ikm = [0x5au8; KEY_LEN];
    let account = derive_account_wrap_key(&SecretBytes::new(ikm.to_vec())).expect("wrap");
    assert_eq!(
        account.expose_bytes(),
        &raw_hkdf_no_salt(&ikm, b"betterm/wrap")
    );

    let recovery = derive_recovery_auth_key(&RecoveryKey::from_bytes(ikm)).expect("recovery");
    assert_eq!(
        recovery.expose_bytes(),
        &raw_hkdf_no_salt(&ikm, b"betterm/recovery-auth")
    );

    let manifest = derive_manifest_key(&VaultKey::from_bytes(ikm)).expect("manifest");
    assert_eq!(
        manifest.expose_bytes(),
        &raw_hkdf_no_salt(&ikm, b"betterm/manifest")
    );
}

#[test]
fn header_mac_is_hmac_sha256_under_hkdf_with_the_betterm_header_label() {
    let ikm = [0x5au8; KEY_LEN];
    let vault = VaultKey::from_bytes(ikm);
    let message = b"header encoding under test";
    let mac_key = raw_hkdf_no_salt(&ikm, b"betterm/header");
    let mut mac = Hmac::<Sha256>::new_from_slice(&mac_key).expect("key");
    mac.update(message);
    let expected = mac.finalize().into_bytes();
    assert_eq!(
        header_mac(&vault, message).expect("mac").as_slice(),
        expected.as_slice()
    );
}

#[test]
fn xchacha20poly1305_draft_a31_seal_reproduces_the_vector() {
    let key = VaultKey::from_bytes(array::<KEY_LEN>(XCHACHA_KEY));
    let nonce: [u8; NONCE_LEN] = array(XCHACHA_IV);
    let sealed =
        seal_with_nonce(&key, nonce, &hex(XCHACHA_AAD), &hex(XCHACHA_PLAINTEXT)).expect("seal");
    assert_eq!(sealed.nonce, nonce);
    let mut expected = hex(XCHACHA_CIPHERTEXT);
    expected.extend_from_slice(&hex(XCHACHA_TAG));
    assert_eq!(sealed.ciphertext, expected);
}

#[test]
fn xchacha20poly1305_draft_a31_open_recovers_the_plaintext() {
    let key = VaultKey::from_bytes(array::<KEY_LEN>(XCHACHA_KEY));
    let mut ciphertext = hex(XCHACHA_CIPHERTEXT);
    ciphertext.extend_from_slice(&hex(XCHACHA_TAG));
    let sealed = Sealed {
        nonce: array(XCHACHA_IV),
        ciphertext,
    };
    let plaintext = open(&key, &hex(XCHACHA_AAD), &sealed).expect("open");
    assert_eq!(plaintext.expose_secret(), hex(XCHACHA_PLAINTEXT).as_slice());
}

#[test]
fn xchacha20poly1305_draft_a31_negative_cases_fail() {
    let key = VaultKey::from_bytes(array::<KEY_LEN>(XCHACHA_KEY));
    let aad = hex(XCHACHA_AAD);
    let mut ciphertext = hex(XCHACHA_CIPHERTEXT);
    ciphertext.extend_from_slice(&hex(XCHACHA_TAG));
    let nonce: [u8; NONCE_LEN] = array(XCHACHA_IV);
    let good = Sealed {
        nonce,
        ciphertext: ciphertext.clone(),
    };
    assert!(open(&key, &aad, &good).is_ok());

    // Wrong AAD.
    assert!(open(&key, b"not the vector aad", &good).is_err());

    // Flipped bit in the tag, which is the last 16 bytes.
    let mut flipped = ciphertext.clone();
    let last = flipped.len() - 1;
    flipped[last] ^= 0x01;
    let tampered = Sealed {
        nonce,
        ciphertext: flipped,
    };
    assert!(open(&key, &aad, &tampered).is_err());

    // Truncated ciphertext: the tag is cut short.
    let truncated = Sealed {
        nonce,
        ciphertext: ciphertext[..ciphertext.len() - 1].to_vec(),
    };
    assert!(open(&key, &aad, &truncated).is_err());
}
