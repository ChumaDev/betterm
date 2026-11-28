//! The JSON form of a host's login, read straight into secret types. The contract's secret fields land here and
//! nowhere else.

use betterm_secret::{SecretBytes, SecretString};
use serde::{Deserialize, Deserializer};

use super::auth::HostAuth;

/// The JSON form of [`HostAuth`]: `{ "kind": "password", "password": ... }` or
/// `{ "kind": "key", "keyPem": ..., "passphrase": ... | null }`.
///
/// Each secret field deserializes straight into its secret type, so no plain string is kept.
#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub(super) enum WireAuth {
    Password {
        #[serde(deserialize_with = "secret_text")]
        password: SecretString,
    },
    Key {
        #[serde(rename = "keyPem", deserialize_with = "secret_bytes")]
        key_pem: SecretBytes,
        #[serde(default, deserialize_with = "optional_secret_text")]
        passphrase: Option<SecretString>,
    },
}

fn secret_text<'de, D>(deserializer: D) -> Result<SecretString, D::Error>
where
    D: Deserializer<'de>,
{
    String::deserialize(deserializer).map(SecretString::new)
}

fn secret_bytes<'de, D>(deserializer: D) -> Result<SecretBytes, D::Error>
where
    D: Deserializer<'de>,
{
    String::deserialize(deserializer).map(|pem| SecretBytes::new(pem.into_bytes()))
}

fn optional_secret_text<'de, D>(deserializer: D) -> Result<Option<SecretString>, D::Error>
where
    D: Deserializer<'de>,
{
    Option::<String>::deserialize(deserializer).map(|text| text.map(SecretString::new))
}

impl From<WireAuth> for HostAuth {
    fn from(wire: WireAuth) -> Self {
        match wire {
            WireAuth::Password { password } => Self::Password(password),
            WireAuth::Key {
                key_pem,
                passphrase,
            } => Self::Key {
                key_pem,
                passphrase,
            },
        }
    }
}
