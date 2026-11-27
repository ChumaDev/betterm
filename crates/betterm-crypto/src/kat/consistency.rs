//! Consistency checks: the labelled helpers and the header MAC against raw calls of the primitives. These compare
//! the code with an independent call of the same primitive. They are not vectors; the vectors are in `crate::vectors`.

use super::rfc9106::argon2id_unvalidated;
use super::*;

/// HKDF-SHA256 with no salt, straight from the hkdf crate. It checks the labelled helpers against an
/// independent call.
fn raw_hkdf_no_salt(ikm: &[u8], info: &[u8]) -> [u8; KEY_LEN] {
    let hkdf = Hkdf::<Sha256>::new(None, ikm);
    let mut out = [0u8; KEY_LEN];
    hkdf.expand(info, &mut out).expect("expand");
    out
}

#[test]
fn folder_wrap_key_matches_a_direct_argon2id_call_with_the_same_parameters() {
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
fn labelled_hkdf_helpers_match_raw_hkdf_calls_with_the_betterm_labels() {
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
fn header_mac_matches_a_raw_hkdf_and_hmac_composition() {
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
