//! Argon2id test vector (RFC 9106) and the consistency check of the validated folder wrap key path.
//! Test builds only. See the module doc of `kat`.

use argon2::{Algorithm, Argon2, AssociatedData, ParamsBuilder, Version};

use super::*;

// RFC 9106, section 5.3: Argon2id version 0x13. Memory 32 KiB, 3 passes, 4 lanes, 32-byte tag.
const RFC9106_PASSWORD: &str = "0101010101010101010101010101010101010101010101010101010101010101";
const RFC9106_SALT: &str = "02020202020202020202020202020202";
const RFC9106_SECRET: &str = "0303030303030303";
const RFC9106_AD: &str = "040404040404040404040404";
const RFC9106_TAG: &str = "0d640df58d78766c08c037a34a8b53c9d01ef0452d75b65eb52520e96b01e659";

/// Argon2id, version 0x13, with a secret and associated data, and no parameter check.
///
/// Test builds only. This is the one route to the argon2 crate that skips `validate_kdf_params`. The RFC 9106
/// vector uses 32 KiB, which is below the production floor (CLAUDE.md rule 14). Production code never calls it.
#[allow(clippy::too_many_arguments)]
pub(super) fn argon2id_unvalidated(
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
