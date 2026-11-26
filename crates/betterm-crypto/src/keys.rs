use core::fmt;

use zeroize::Zeroize;

use crate::constants::KEY_LEN;

/// The text that `Debug` prints in place of key bytes.
const REDACTED: &str = "[redacted]";

/// Generates a 32-byte secret key newtype.
///
/// Each generated type zeroizes its bytes on drop and prints as `[redacted]`.
/// It implements neither `Display`, `Clone`, `Copy`, nor the serde traits.
macro_rules! secret_key {
    ($(#[$meta:meta])* $name:ident) => {
        $(#[$meta])*
        pub struct $name([u8; KEY_LEN]);

        impl $name {
            /// Wraps raw key bytes.
            ///
            /// The caller's copy of the array is not zeroized by this call.
            /// Zeroize it after this call.
            #[must_use]
            pub fn from_bytes(bytes: [u8; KEY_LEN]) -> Self {
                Self(bytes)
            }

            /// Borrows the key bytes.
            ///
            /// Keep the borrow short. Never log, format, or persist the result.
            #[must_use]
            pub fn expose_bytes(&self) -> &[u8; KEY_LEN] {
                &self.0
            }
        }

        impl Drop for $name {
            fn drop(&mut self) {
                self.0.zeroize();
            }
        }

        impl fmt::Debug for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(REDACTED)
            }
        }
    };
}

secret_key!(
    /// Wraps the Vault Key. Derived from the OPAQUE export key for a server account
    /// (HKDF-SHA256, `betterm/wrap`), or from the password with Argon2id for a folder vault.
    WrapKey
);

secret_key!(
    /// Wraps the Vault Key for local unlock. Argon2id(password, device salt, local parameters).
    /// Its salt never leaves the device (ADR 0005).
    LocalUnlockKey
);

secret_key!(
    /// Random 32 bytes. Encrypts every record. Lives in memory while the vault is unlocked.
    VaultKey
);

secret_key!(
    /// Random 32 bytes, shown once to the user as a recovery code. Never stored by Betterm.
    RecoveryKey
);

secret_key!(
    /// HKDF-SHA256(Recovery Key, `betterm/recovery-auth`). Sent to the server over TLS.
    /// The server stores a salted hash of it (ADR 0006).
    RecoveryAuthKey
);

secret_key!(
    /// HKDF-SHA256(Vault Key, `betterm/manifest`). Encrypts the manifest (ADR 0007).
    ManifestKey
);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_key_type_debug_prints_redacted() {
        let bytes = [0x5a; KEY_LEN];
        let rendered = [
            format!("{:?}", WrapKey::from_bytes(bytes)),
            format!("{:?}", LocalUnlockKey::from_bytes(bytes)),
            format!("{:?}", VaultKey::from_bytes(bytes)),
            format!("{:?}", RecoveryKey::from_bytes(bytes)),
            format!("{:?}", RecoveryAuthKey::from_bytes(bytes)),
            format!("{:?}", ManifestKey::from_bytes(bytes)),
        ];
        for text in rendered {
            assert_eq!(text, "[redacted]");
        }
    }

    #[test]
    fn key_bytes_round_trip_through_expose() {
        let bytes = [7u8; KEY_LEN];
        let key = VaultKey::from_bytes(bytes);
        assert_eq!(key.expose_bytes(), &bytes);
    }
}
