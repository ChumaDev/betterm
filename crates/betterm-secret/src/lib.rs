#![forbid(unsafe_code)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]
//! Secret value types for Betterm (ADR 0009).
//!
//! [`SecretString`] and [`SecretBytes`] hold secret text and secret bytes. Each one:
//!
//! - zeroizes its contents when it is dropped,
//! - prints as `[redacted]` in `Debug` output, and
//! - implements neither `Display`, nor `Clone`, nor `Copy`, nor the serde traits.
//!
//! A secret therefore cannot be formatted, copied, or serialized by accident.
//! Read the value through `expose_secret`, keep the borrow short, and never log
//! or persist the result.
//!
//! This crate has no internal dependencies (ADR 0001, section Dependency rules). Its only
//! external dependency is `zeroize`.

use core::fmt;

use zeroize::Zeroize;

/// The text that `Debug` prints in place of any secret.
const REDACTED: &str = "[redacted]";

#[cfg(test)]
thread_local! {
    /// Counts the wipes that ran on this thread. Only tests read it.
    static WIPES: core::cell::Cell<usize> = const { core::cell::Cell::new(0) };
}

/// Records one wipe. It does nothing outside tests.
#[cfg(test)]
fn record_wipe() {
    WIPES.with(|wipes| wipes.set(wipes.get() + 1));
}

/// Records one wipe. It does nothing outside tests.
#[cfg(not(test))]
fn record_wipe() {}

/// Secret text: a master password, a passphrase, or a snippet body.
///
/// The text is stored in a boxed `str` with no spare capacity, so no unused
/// copy of it is kept. `new` zeroizes the `String` it is given.
///
/// Formatting and copying are refused at compile time:
///
/// ```compile_fail
/// let secret = betterm_secret::SecretString::new(String::from("pw"));
/// let _ = format!("{secret}");
/// ```
///
/// ```compile_fail
/// let secret = betterm_secret::SecretString::new(String::from("pw"));
/// let _copy = secret.clone();
/// ```
pub struct SecretString(Box<str>);

impl SecretString {
    /// Takes ownership of `value` and zeroizes its buffer, spare capacity included, before this returns.
    /// Copies left by earlier reallocations of that buffer are outside this call's reach.
    #[must_use]
    pub fn new(mut value: String) -> Self {
        let stored: Box<str> = value.as_str().into();
        value.zeroize();
        Self(stored)
    }

    /// Borrows the secret text. Keep the borrow short, and never log or persist the result.
    #[must_use]
    pub fn expose_secret(&self) -> &str {
        &self.0
    }

    /// Overwrites the stored text with zeros, keeping its length. `Drop` calls this.
    fn wipe(&mut self) {
        self.0.zeroize();
        record_wipe();
    }
}

impl Drop for SecretString {
    fn drop(&mut self) {
        self.wipe();
    }
}

impl fmt::Debug for SecretString {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(REDACTED)
    }
}

/// Secret bytes: private key material.
///
/// The bytes are stored in a boxed slice with no spare capacity, so no unused
/// copy of them is kept. `new` zeroizes the `Vec` it is given.
///
/// Formatting and copying are refused at compile time:
///
/// ```compile_fail
/// let secret = betterm_secret::SecretBytes::new(vec![1, 2, 3]);
/// let _ = format!("{secret}");
/// ```
///
/// ```compile_fail
/// let secret = betterm_secret::SecretBytes::new(vec![1, 2, 3]);
/// let _copy = secret.clone();
/// ```
pub struct SecretBytes(Box<[u8]>);

impl SecretBytes {
    /// Takes ownership of `value` and zeroizes its buffer, spare capacity included, before this returns.
    /// Copies left by earlier reallocations of that buffer are outside this call's reach.
    #[must_use]
    pub fn new(mut value: Vec<u8>) -> Self {
        let stored: Box<[u8]> = value.as_slice().into();
        value.zeroize();
        Self(stored)
    }

    /// Borrows the secret bytes. Keep the borrow short, and never log or persist the result.
    #[must_use]
    pub fn expose_secret(&self) -> &[u8] {
        &self.0
    }

    /// Overwrites the stored bytes with zeros, keeping their length. `Drop` calls this.
    fn wipe(&mut self) {
        self.0.zeroize();
        record_wipe();
    }
}

impl Drop for SecretBytes {
    fn drop(&mut self) {
        self.wipe();
    }
}

impl fmt::Debug for SecretBytes {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(REDACTED)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wipes() -> usize {
        WIPES.with(core::cell::Cell::get)
    }

    #[test]
    fn secret_string_debug_shows_no_text() {
        let secret = SecretString::new("correct horse battery".to_owned());
        assert_eq!(format!("{secret:?}"), "[redacted]");
        assert!(!format!("{secret:#?}").contains("horse"));
    }

    #[test]
    fn secret_bytes_debug_shows_no_bytes() {
        let secret = SecretBytes::new(vec![0xde, 0xad, 0xbe, 0xef, 171, 205]);
        let rendered = format!("{secret:?}");
        assert_eq!(rendered, "[redacted]");
        assert!(!rendered.chars().any(|c| c.is_ascii_digit()));
        assert!(!format!("{secret:#?}").contains("0x"));
    }

    #[test]
    fn expose_returns_the_value_only_on_request() {
        assert_eq!(
            SecretString::new("hunter2".to_owned()).expose_secret(),
            "hunter2"
        );
        assert_eq!(SecretBytes::new(vec![1, 2, 3]).expose_secret(), &[1, 2, 3]);
    }

    #[test]
    fn wipe_overwrites_the_bytes_and_keeps_their_length() {
        let mut secret = SecretBytes::new(vec![0xAA; 32]);
        secret.wipe();
        assert_eq!(secret.expose_secret(), &[0u8; 32][..]);
    }

    #[test]
    fn wipe_overwrites_the_text_and_keeps_its_length() {
        let mut secret = SecretString::new("hunter2".to_owned());
        secret.wipe();
        assert_eq!(secret.expose_secret().len(), 7);
        assert!(secret.expose_secret().bytes().all(|byte| byte == 0));
    }

    // Limit: once the allocation is freed, its bytes cannot be read from safe code,
    // and the workspace forbids `unsafe`. So this test checks that `Drop` runs the
    // wipe. The two wipe tests above check that the wipe zeroes the contents.
    #[test]
    fn dropping_a_secret_runs_the_wipe() {
        let before = wipes();
        drop(SecretBytes::new(vec![1, 2, 3]));
        drop(SecretString::new("pw".to_owned()));
        assert_eq!(wipes(), before + 2);
    }
}
