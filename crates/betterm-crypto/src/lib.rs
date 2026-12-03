#![forbid(unsafe_code)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]
//! Cryptographic primitives and the key hierarchy for Betterm.
//!
//! This crate is pure: it performs no I/O. It composes vetted crates and does
//! not implement any primitive itself (CLAUDE.md rule 1). See
//! `docs/ARCHITECTURE.md` section 6 for the key hierarchy and
//! `docs/adr/0009-kdf-and-secret-memory.md` for the Argon2id bounds.
//!
//! The primitives and their uses:
//!   - Argon2id (version 0x13, 32-byte output) through [`derive_folder_wrap_key`] and
//!     [`derive_local_unlock_key`]. Every call validates its parameters first.
//!   - HKDF-SHA256 with no salt and the labels in [`constants`], through the
//!     `derive_*` functions and the header MAC key.
//!   - XChaCha20-Poly1305 through [`seal`] and [`open`], with a fresh random nonce per seal.
//!   - HMAC-SHA256 for the header MAC through [`header_mac`] and [`verify_header_mac`].
//!   - The Recovery Key and its Base32 code through [`generate_recovery_key`],
//!     [`encode_recovery_key`] and [`decode_recovery_key`].
//!
//! Known-answer vectors from RFC 9106 (Argon2id), RFC 5869 (HKDF-SHA256), and the draft
//! XChaCha20-Poly1305 appendix are checked in the test-only `kat` module.
//!
//! Numeric limits and HKDF labels live in [`constants`]. Secret values use the
//! types of the `betterm_secret` crate. Key bytes use the newtypes exported here.

mod aead;
pub mod constants;
mod error;
#[cfg(test)]
mod kat;
mod kdf;
mod keys;
mod mac;
mod recovery;
#[cfg(test)]
mod testing;
#[cfg(test)]
mod vectors;

pub use aead::{NONCE_LEN, Sealed, open, seal};
pub use error::CryptoError;
pub use kdf::{
    KdfParams, derive_account_wrap_key, derive_folder_wrap_key, derive_local_unlock_key,
    derive_manifest_key, derive_recovery_auth_key, validate_kdf_params,
};
pub use keys::{LocalUnlockKey, ManifestKey, RecoveryAuthKey, RecoveryKey, VaultKey, WrapKey};
pub use mac::{header_mac, verify_header_mac};
pub use recovery::{decode_recovery_key, encode_recovery_key, generate_recovery_key};
