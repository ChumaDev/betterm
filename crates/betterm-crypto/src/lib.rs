#![forbid(unsafe_code)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]
//! Cryptographic primitives and the key hierarchy for Betterm.
//!
//! This crate is pure: it performs no I/O. It composes vetted crates and does
//! not implement any primitive itself. See `docs/ARCHITECTURE.md` section 6 for
//! the key hierarchy and `docs/adr/0009-kdf-and-secret-memory.md` for the
//! Argon2id bounds.
//!
//! Every primitive function currently returns [`CryptoError::NotImplemented`].
//! Argon2id, HKDF, and XChaCha20-Poly1305 bodies arrive in milestone M1, together
//! with their known-answer vectors:
//!   - Argon2id: the RFC 9106 reference vectors.
//!   - HKDF-SHA256: the RFC 5869 test cases, with the labels in [`constants`].
//!   - XChaCha20-Poly1305: the draft-irtf-cfrg-xchacha vectors, plus negative
//!     cases (wrong AAD, flipped tag bit, truncated ciphertext must all fail).
//!
//! Numeric limits and HKDF labels live in [`constants`]. Secret values use the
//! types of the `betterm_secret` crate. Key bytes use the newtypes exported here.

mod aead;
pub mod constants;
mod error;
mod kdf;
mod keys;

pub use aead::{NONCE_LEN, Sealed, open, seal};
pub use error::CryptoError;
pub use kdf::{
    KdfParams, derive_account_wrap_key, derive_folder_wrap_key, derive_local_unlock_key,
    derive_manifest_key, derive_recovery_auth_key, validate_kdf_params,
};
pub use keys::{LocalUnlockKey, ManifestKey, RecoveryAuthKey, RecoveryKey, VaultKey, WrapKey};
