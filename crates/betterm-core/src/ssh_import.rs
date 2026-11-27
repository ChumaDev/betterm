//! Importing hosts from an OpenSSH config file. This module reads files. The parser in `ssh_config` does not.
//!
//! The import never parses a key and never decrypts one. A key is classified from its PEM header and, for the
//! OpenSSH format, from the cipher name in the first bytes of its body. Only that fixed header is decoded. The key
//! bytes are read into [`SecretBytes`], which zeroizes them when they are dropped.

use core::fmt;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use betterm_secret::SecretBytes;
use serde::Serialize;

use crate::error::{CoreError, ErrorCode};
use crate::host::{HostAuth, HostInput, HostView};
use crate::ssh_config::{self, Unsupported};

/// The port of a host with no `Port` line.
const DEFAULT_PORT: u16 = 22;
/// The largest key file that the import reads. A key is a few kilobytes.
const KEY_FILE_LIMIT_BYTES: u64 = 64 * 1024;
/// The largest config file that the import reads.
const CONFIG_FILE_LIMIT_BYTES: u64 = 1024 * 1024;
/// The identity files that OpenSSH tries when a host names none, in its order.
const DEFAULT_IDENTITY_FILES: [&str; 4] = [
    "~/.ssh/id_ed25519",
    "~/.ssh/id_ecdsa",
    "~/.ssh/id_rsa",
    "~/.ssh/id_dsa",
];
/// The magic at the start of an OpenSSH private key, before its binary fields.
const OPENSSH_MAGIC: &[u8] = b"openssh-key-v1\0";
/// The base64 characters that cover the magic, a four-byte length, and the four-byte cipher name `none`. Sixty-four
/// characters hold forty-eight bytes, and the header takes twenty-three of them.
const OPENSSH_HEADER_CHARS: usize = 64;

/// Why an alias was not imported. Each reason serializes as its contract code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum SkipReason {
    /// The alias has no `HostName`, and the alias is not a plausible host name to use in its place.
    NoHostname,
    /// The key needs a passphrase, and the import does not take one.
    PassphraseProtectedKey,
    /// No identity file of the host could be read as a private key.
    KeyUnreadable,
    /// An `Include` line. The alias is reported as `Include`, and the included file is not followed.
    IncludeNotSupported,
    /// A `Match` line. The alias is reported as `Match`, and its block is not evaluated.
    MatchNotSupported,
}

impl SkipReason {
    /// The contract code, for example `key-unreadable`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::NoHostname => "no-hostname",
            Self::PassphraseProtectedKey => "passphrase-protected-key",
            Self::KeyUnreadable => "key-unreadable",
            Self::IncludeNotSupported => "include-not-supported",
            Self::MatchNotSupported => "match-not-supported",
        }
    }
}

/// An alias that the import did not add. It serializes as the contract's `{ alias, reason }`.
#[derive(Clone, PartialEq, Eq, Serialize)]
pub struct SkippedHost {
    /// The alias from the config file, or the directive name `Include` or `Match`.
    pub alias: String,
    /// Why it was not added.
    pub reason: SkipReason,
}

impl fmt::Debug for SkippedHost {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // The alias is a host name, so the debug view shows the reason only.
        f.debug_struct("SkippedHost")
            .field("reason", &self.reason)
            .finish_non_exhaustive()
    }
}

/// The result of an import. It serializes as the contract's `ImportResult`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ImportResult {
    /// The hosts that the import added, in the order of the config file.
    pub imported: Vec<HostView>,
    /// The aliases that were not added, with their reasons.
    pub skipped: Vec<SkippedHost>,
}

/// Where `~` and the default user name come from. The desktop path reads the environment. The tests pass their own.
pub(crate) struct Environment<'a> {
    /// The home directory, or `None` when there is none.
    pub(crate) home: Option<&'a Path>,
    /// The user name of the local user, or `None` when it is unknown.
    pub(crate) local_user: Option<&'a str>,
}

/// What an import will add, and what it will skip.
pub(crate) struct Plan {
    /// The hosts to add, each with its key.
    pub(crate) candidates: Vec<HostInput>,
    /// The aliases that are not added, with their reasons.
    pub(crate) skipped: Vec<SkippedHost>,
}

/// Plans the import of `text`. `is_present` reports whether a host with this alias and host name is already stored.
/// Such an alias is left out of both lists, because it is already there.
///
/// Key files are read here, so a planned host already has its key.
///
/// # Errors
///
/// Returns `invalid-input` for a `Port` value that is not 1 to 65535, and for a host with no `User` line when the
/// local user name is unknown.
pub(crate) fn plan(
    text: &str,
    env: &Environment<'_>,
    is_present: impl Fn(&str, &str) -> bool,
) -> Result<Plan, CoreError> {
    let config = ssh_config::parse(text).map_err(|_| CoreError::of(ErrorCode::InvalidInput))?;

    let mut skipped: Vec<SkippedHost> = config
        .unsupported()
        .iter()
        .map(|unsupported| match unsupported {
            Unsupported::Include => SkippedHost {
                alias: "Include".to_owned(),
                reason: SkipReason::IncludeNotSupported,
            },
            Unsupported::Match => SkippedHost {
                alias: "Match".to_owned(),
                reason: SkipReason::MatchNotSupported,
            },
        })
        .collect();

    let mut candidates = Vec::new();
    for alias in config.aliases() {
        let effective = config.effective(alias);
        let Some(hostname) = hostname_of(alias, effective.hostname.as_deref()) else {
            skipped.push(SkippedHost {
                alias: alias.clone(),
                reason: SkipReason::NoHostname,
            });
            continue;
        };
        if is_present(alias.as_str(), &hostname) {
            continue;
        }
        let username = effective
            .user
            .or_else(|| env.local_user.map(str::to_owned))
            .ok_or_else(|| CoreError::of(ErrorCode::InvalidInput))?;
        let port = effective.port.unwrap_or(DEFAULT_PORT);
        match identity_key(&effective.identity_files, env.home) {
            Ok(key_pem) => candidates.push(HostInput {
                name: alias.clone(),
                group: None,
                hostname,
                port,
                username,
                tags: Vec::new(),
                auth: Some(HostAuth::Key {
                    key_pem,
                    passphrase: None,
                }),
            }),
            Err(reason) => skipped.push(SkippedHost {
                alias: alias.clone(),
                reason,
            }),
        }
    }
    Ok(Plan {
        candidates,
        skipped,
    })
}

/// The host name to connect to. A `HostName` value is used when there is one, and it must be usable. Without one,
/// the alias is used when it is a plausible host name.
fn hostname_of(alias: &str, configured: Option<&str>) -> Option<String> {
    match configured {
        Some(name) => usable_hostname(name).then(|| name.to_owned()),
        None => plausible_hostname(alias).then(|| alias.to_owned()),
    }
}

/// A `HostName` value is usable when it is not blank and holds no space or control character. These are the same
/// checks that adding a host makes.
fn usable_hostname(name: &str) -> bool {
    !name.trim().is_empty() && !name.chars().any(|c| c.is_whitespace() || c.is_control())
}

/// A name that can stand as a host name: dot-separated labels of letters, digits, hyphens and underscores, with no
/// label that starts or ends with a hyphen, and at most 253 characters in all.
pub(crate) fn plausible_hostname(name: &str) -> bool {
    name.len() <= 253
        && name.split('.').all(|label| {
            !label.is_empty()
                && label.len() <= 63
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        })
}

/// The key of a host. Its identity files are tried in order, and the first one that is an unencrypted private key
/// wins. A host with no identity file tries the OpenSSH defaults.
///
/// # Errors
///
/// Returns [`SkipReason::PassphraseProtectedKey`] when no usable key is found and some key needs a passphrase.
/// Otherwise it returns [`SkipReason::KeyUnreadable`].
fn identity_key(identity_files: &[String], home: Option<&Path>) -> Result<SecretBytes, SkipReason> {
    let candidates: Vec<&str> = if identity_files.is_empty() {
        DEFAULT_IDENTITY_FILES.to_vec()
    } else {
        identity_files.iter().map(String::as_str).collect()
    };
    let mut encrypted_seen = false;
    for raw in candidates {
        let Some(path) = identity_path(raw, home) else {
            continue;
        };
        match read_key(&path) {
            KeyRead::Usable(key_pem) => return Ok(key_pem),
            KeyRead::Encrypted => encrypted_seen = true,
            KeyRead::Unreadable => {}
        }
    }
    Err(if encrypted_seen {
        SkipReason::PassphraseProtectedKey
    } else {
        SkipReason::KeyUnreadable
    })
}

/// The file that an identity line names. `~/` is the home directory. An absolute path stands as it is. Any other
/// relative path is taken from the `.ssh` folder of the home directory.
fn identity_path(raw: &str, home: Option<&Path>) -> Option<PathBuf> {
    if let Some(rest) = raw.strip_prefix("~/") {
        return home.map(|home| home.join(rest));
    }
    let path = Path::new(raw);
    if path.is_absolute() {
        Some(path.to_path_buf())
    } else {
        home.map(|home| home.join(".ssh").join(path))
    }
}

/// What reading a key file found.
enum KeyRead {
    /// An unencrypted private key, in its PEM or OpenSSH text.
    Usable(SecretBytes),
    /// A private key that needs a passphrase.
    Encrypted,
    /// Not a file, too large, not readable, or not a private key.
    Unreadable,
}

/// Reads a key file as bytes and classifies it. The bytes stay in [`SecretBytes`], and a key that is not used is
/// dropped, which zeroizes it. A failure gives no detail, so it names no path.
fn read_key(path: &Path) -> KeyRead {
    let Ok(metadata) = fs::metadata(path) else {
        return KeyRead::Unreadable;
    };
    if !metadata.is_file() || metadata.len() > KEY_FILE_LIMIT_BYTES {
        return KeyRead::Unreadable;
    }
    let Ok(bytes) = fs::read(path) else {
        return KeyRead::Unreadable;
    };
    let key_pem = SecretBytes::new(bytes);
    match classify_key(key_pem.expose_secret()) {
        KeyKind::Plain => KeyRead::Usable(key_pem),
        KeyKind::Encrypted => KeyRead::Encrypted,
        KeyKind::Unreadable => KeyRead::Unreadable,
    }
}

/// What a key file holds, as far as the header shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum KeyKind {
    /// A private key with no passphrase.
    Plain,
    /// A private key that needs a passphrase.
    Encrypted,
    /// Not a private key that the header identifies.
    Unreadable,
}

/// Classifies key text from its header. It is pure, so the tests use inline fixtures.
///
/// The PEM label must end in `PRIVATE KEY`. A label or a header line that contains `ENCRYPTED` means a passphrase.
/// For the OpenSSH format, the cipher name in the first bytes of the body decides, and `none` means no passphrase.
pub(crate) fn classify_key(bytes: &[u8]) -> KeyKind {
    let Ok(text) = std::str::from_utf8(bytes) else {
        return KeyKind::Unreadable;
    };
    let mut lines = text.lines();
    let Some(begin) = lines.find(|line| line.starts_with("-----BEGIN ")) else {
        return KeyKind::Unreadable;
    };
    let begin = begin.trim_end();
    if !begin.ends_with("PRIVATE KEY-----") {
        return KeyKind::Unreadable;
    }
    if begin.contains("ENCRYPTED") {
        return KeyKind::Encrypted;
    }
    let body: Vec<&str> = lines
        .take_while(|line| !line.starts_with("-----END "))
        .collect();
    if begin.contains("OPENSSH PRIVATE KEY") {
        return openssh_kind(&body);
    }
    // A legacy PEM key marks an encrypted body with a header line such as `Proc-Type: 4,ENCRYPTED`.
    if body.iter().any(|line| line.contains("ENCRYPTED")) {
        KeyKind::Encrypted
    } else {
        KeyKind::Plain
    }
}

/// Reads the cipher name of an OpenSSH key body. Only the first forty-eight bytes are decoded. They hold the magic,
/// a length, and the cipher name, and no key material.
fn openssh_kind(body: &[&str]) -> KeyKind {
    let encoded: String = body
        .iter()
        .flat_map(|line| line.chars())
        .filter(|c| !c.is_ascii_whitespace())
        .take(OPENSSH_HEADER_CHARS)
        .collect();
    let Ok(header) = STANDARD.decode(&encoded) else {
        return KeyKind::Unreadable;
    };
    let Some(rest) = header.strip_prefix(OPENSSH_MAGIC) else {
        return KeyKind::Unreadable;
    };
    let Some(&[a, b, c, d]) = rest.get(..4) else {
        return KeyKind::Unreadable;
    };
    // The only cipher name of four bytes is `none`. Any other name is an encrypted key.
    if u32::from_be_bytes([a, b, c, d]) != 4 {
        return KeyKind::Encrypted;
    }
    match rest.get(4..8) {
        Some(name) if name == &b"none"[..] => KeyKind::Plain,
        Some(_) => KeyKind::Encrypted,
        None => KeyKind::Unreadable,
    }
}

/// Reads the config file at `path`. It refuses a file that is not a regular file or is too large.
pub(crate) fn read_config(path: &Path) -> Result<String, CoreError> {
    let metadata = fs::metadata(path).map_err(io_error)?;
    if !metadata.is_file() || metadata.len() > CONFIG_FILE_LIMIT_BYTES {
        return Err(CoreError::of(ErrorCode::InvalidInput));
    }
    let bytes = fs::read(path).map_err(io_error)?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// Maps a failure to read a file. The message of the system error is dropped, so no path reaches the error.
fn io_error(error: std::io::Error) -> CoreError {
    match error.kind() {
        std::io::ErrorKind::NotFound => CoreError::of(ErrorCode::NotFound),
        std::io::ErrorKind::PermissionDenied => CoreError::of(ErrorCode::PermissionDenied),
        _ => CoreError::of(ErrorCode::InvalidInput),
    }
}

/// The path of the config file to import. `None` names `.ssh/config` of the home directory. A path is used as it
/// is, and it must be non-empty and hold no NUL byte.
pub(crate) fn config_path(path: Option<&str>, home: Option<&Path>) -> Result<PathBuf, CoreError> {
    match path {
        Some(path) if path.is_empty() || path.contains('\0') => {
            Err(CoreError::of(ErrorCode::InvalidInput))
        }
        Some(path) => Ok(PathBuf::from(path)),
        None => home
            .map(|home| home.join(".ssh").join("config"))
            .ok_or_else(|| CoreError::of(ErrorCode::NotFound)),
    }
}

/// The home directory: `HOME`, or `USERPROFILE` where `HOME` is not set. An empty value counts as not set.
pub(crate) fn home_dir() -> Option<PathBuf> {
    non_empty_env("HOME")
        .or_else(|| non_empty_env("USERPROFILE"))
        .map(PathBuf::from)
}

/// The user name of the local user, from the first of `USER`, `LOGNAME` and `USERNAME` that is set.
pub(crate) fn local_user_name() -> Option<String> {
    ["USER", "LOGNAME", "USERNAME"]
        .into_iter()
        .find_map(|name| non_empty_env(name)?.into_string().ok())
        .filter(|user| !user.trim().is_empty())
}

fn non_empty_env(name: &str) -> Option<OsString> {
    std::env::var_os(name).filter(|value| !value.is_empty())
}

#[cfg(test)]
pub(crate) mod tests {
    use serde_json::json;
    use uuid::Uuid;

    use super::*;

    /// A temporary folder that the test removes when it ends. Its files are test fixtures, and none is a real key.
    pub(crate) struct Scratch(PathBuf);

    impl Scratch {
        pub(crate) fn new(label: &str) -> Self {
            let path =
                std::env::temp_dir().join(format!("betterm-core-{label}-{}", Uuid::now_v7()));
            fs::create_dir_all(&path).expect("a temporary folder");
            Self(path)
        }

        pub(crate) fn path(&self) -> &Path {
            &self.0
        }

        /// Writes a file under the folder, creating its parents, and returns its path.
        pub(crate) fn write(&self, relative: &str, contents: &str) -> PathBuf {
            let path = self.0.join(relative);
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent).expect("a folder for the fixture");
            }
            fs::write(&path, contents).expect("the fixture is written");
            path
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    /// An OpenSSH key header with the given cipher name, then filler. It is a fixture for the header check only, and
    /// it is not a key.
    fn openssh_fixture(cipher: &[u8]) -> String {
        let mut blob = OPENSSH_MAGIC.to_vec();
        blob.extend_from_slice(
            &u32::try_from(cipher.len())
                .expect("a short cipher name")
                .to_be_bytes(),
        );
        blob.extend_from_slice(cipher);
        blob.extend_from_slice(&[0_u8; 48]);
        format!(
            "-----BEGIN OPENSSH PRIVATE KEY-----\n{}\n-----END OPENSSH PRIVATE KEY-----\n",
            STANDARD.encode(blob)
        )
    }

    /// The fixture of an unencrypted key, which the import takes.
    pub(crate) fn plain_key() -> String {
        openssh_fixture(b"none")
    }

    /// The fixture of an encrypted key, which the import refuses.
    fn encrypted_key() -> String {
        openssh_fixture(b"aes256-ctr")
    }

    const PLAIN_LEGACY_PEM: &str =
        "-----BEGIN RSA PRIVATE KEY-----\nMIIBOgIBAAJBAK\n-----END RSA PRIVATE KEY-----\n";
    const ENCRYPTED_LEGACY_PEM: &str = "-----BEGIN RSA PRIVATE KEY-----\nProc-Type: 4,ENCRYPTED\nDEK-Info: AES-128-CBC,0123\n\nMIIBOgIBAAJBAK\n-----END RSA PRIVATE KEY-----\n";
    const ENCRYPTED_PKCS8: &str = "-----BEGIN ENCRYPTED PRIVATE KEY-----\nMIIBvTBXBgkq\n-----END ENCRYPTED PRIVATE KEY-----\n";
    const PLAIN_PKCS8: &str =
        "-----BEGIN PRIVATE KEY-----\nMIIBVQIBADANBg\n-----END PRIVATE KEY-----\n";
    const PUBLIC_KEY_LINE: &str =
        "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIDhVMjZGhlXoIZTFmBbwObjbsoDW4Fm/UHTEkFppNQbZ\n";
    const CERTIFICATE: &str =
        "-----BEGIN CERTIFICATE-----\nMIIBOgIBAAJBAK\n-----END CERTIFICATE-----\n";

    fn no_hosts_stored(_alias: &str, _hostname: &str) -> bool {
        false
    }

    /// The fields of a planned host that the tests compare: alias, host name, port, user name, and key bytes.
    fn summary(input: &HostInput) -> (String, String, u16, String, Vec<u8>) {
        let key = match &input.auth {
            Some(HostAuth::Key { key_pem, .. }) => key_pem.expose_secret().to_vec(),
            _ => panic!("the plan gives every host a key"),
        };
        (
            input.name.clone(),
            input.hostname.clone(),
            input.port,
            input.username.clone(),
            key,
        )
    }

    #[test]
    fn classify_key_reads_the_pem_label_and_the_openssh_cipher() {
        let cases: Vec<(String, KeyKind)> = vec![
            (plain_key(), KeyKind::Plain),
            (encrypted_key(), KeyKind::Encrypted),
            (
                openssh_fixture(b"chacha20-poly1305@openssh.com"),
                KeyKind::Encrypted,
            ),
            (PLAIN_LEGACY_PEM.to_owned(), KeyKind::Plain),
            (ENCRYPTED_LEGACY_PEM.to_owned(), KeyKind::Encrypted),
            (ENCRYPTED_PKCS8.to_owned(), KeyKind::Encrypted),
            (PLAIN_PKCS8.to_owned(), KeyKind::Plain),
        ];
        for (text, kind) in cases {
            assert_eq!(classify_key(text.as_bytes()), kind, "fixture: {text}");
        }
    }

    #[test]
    fn classify_key_refuses_what_is_not_a_private_key() {
        let cases: Vec<&[u8]> = vec![
            PUBLIC_KEY_LINE.as_bytes(),
            CERTIFICATE.as_bytes(),
            b"",
            &[0xff, 0xfe, 0x00],
            b"-----BEGIN OPENSSH PRIVATE KEY-----\nAAAA\n-----END OPENSSH PRIVATE KEY-----\n",
            b"-----BEGIN OPENSSH PRIVATE KEY-----\n!!!!\n-----END OPENSSH PRIVATE KEY-----\n",
        ];
        for bytes in cases {
            assert_eq!(classify_key(bytes), KeyKind::Unreadable);
        }
    }

    #[test]
    fn classify_key_reads_a_wrapped_openssh_body() {
        // The same key as a fixture, with its body wrapped across short lines, as ssh-keygen writes it.
        let mut blob = OPENSSH_MAGIC.to_vec();
        blob.extend_from_slice(&4_u32.to_be_bytes());
        blob.extend_from_slice(b"none");
        blob.extend_from_slice(&[0_u8; 48]);
        let encoded = STANDARD.encode(blob);
        let mut wrapped = String::from("-----BEGIN OPENSSH PRIVATE KEY-----\n");
        for chunk in encoded.as_bytes().chunks(16) {
            wrapped.push_str(std::str::from_utf8(chunk).expect("base64 is ASCII"));
            wrapped.push('\n');
        }
        wrapped.push_str("-----END OPENSSH PRIVATE KEY-----\n");
        assert_eq!(classify_key(wrapped.as_bytes()), KeyKind::Plain);
    }

    #[test]
    fn every_skip_reason_serializes_as_its_contract_code() {
        let cases = [
            (SkipReason::NoHostname, "no-hostname"),
            (
                SkipReason::PassphraseProtectedKey,
                "passphrase-protected-key",
            ),
            (SkipReason::KeyUnreadable, "key-unreadable"),
            (SkipReason::IncludeNotSupported, "include-not-supported"),
            (SkipReason::MatchNotSupported, "match-not-supported"),
        ];
        for (reason, code) in cases {
            assert_eq!(reason.as_str(), code);
            assert_eq!(
                serde_json::to_value(reason).expect("serializes"),
                json!(code)
            );
        }
    }

    #[test]
    fn a_skipped_host_serializes_with_its_alias_and_reason_but_debugs_without_the_alias() {
        let skipped = SkippedHost {
            alias: "secret-alias.example".to_owned(),
            reason: SkipReason::KeyUnreadable,
        };
        assert_eq!(
            serde_json::to_value(&skipped).expect("serializes"),
            json!({ "alias": "secret-alias.example", "reason": "key-unreadable" })
        );
        assert!(!format!("{skipped:?}").contains("secret-alias"));
    }

    #[test]
    fn plausible_hostnames_are_labels_of_letters_digits_hyphens_and_underscores() {
        for name in ["web", "10.0.0.1", "my_host.example.test", "a-b"] {
            assert!(plausible_hostname(name), "{name}");
        }
        let long_label = "x".repeat(64);
        for name in [
            "",
            "-leading",
            "trailing-",
            "a..b",
            "two words",
            "tab\tname",
            long_label.as_str(),
        ] {
            assert!(!plausible_hostname(name), "{name}");
        }
    }

    #[test]
    fn a_host_name_must_be_usable_when_it_is_given() {
        assert!(usable_hostname("fe80::1"));
        assert!(!usable_hostname(""));
        assert!(!usable_hostname("two words"));
        assert_eq!(
            hostname_of("alias", Some("real.example.test")).as_deref(),
            Some("real.example.test")
        );
        assert_eq!(hostname_of("bad alias", None), None);
        assert_eq!(hostname_of("web", None).as_deref(), Some("web"));
    }

    #[test]
    fn an_identity_line_resolves_under_home_or_as_an_absolute_path() {
        let home = Path::new("/home/unit");
        assert_eq!(
            identity_path("~/.ssh/key", Some(home)),
            Some(PathBuf::from("/home/unit/.ssh/key"))
        );
        assert_eq!(
            identity_path("keys/key", Some(home)),
            Some(PathBuf::from("/home/unit/.ssh/keys/key"))
        );
        assert_eq!(
            identity_path("/opt/key", Some(home)),
            Some(PathBuf::from("/opt/key"))
        );
        assert_eq!(identity_path("~/.ssh/key", None), None);
    }

    #[test]
    fn a_plan_imports_concrete_aliases_and_skips_each_with_its_reason() {
        let scratch = Scratch::new("plan");
        let plain = scratch.write("keys/plain", &plain_key());
        let locked = scratch.write("keys/locked", &encrypted_key());
        let config = format!(
            "\
Host *
  User everyone
Host plain-box
  HostName plain.example.test
  Port 2200
  IdentityFile {plain}
Host bare
  IdentityFile {plain}
Host locked
  HostName locked.example.test
  IdentityFile {locked}
Host missing
  HostName missing.example.test
  IdentityFile {missing}
Host \"bad alias\"
  IdentityFile {plain}
Host wild*
  IdentityFile {plain}
Include extra.conf
Match host bare
  User ignored
",
            plain = plain.display(),
            locked = locked.display(),
            missing = scratch.path().join("keys/nope").display(),
        );
        let env = Environment {
            home: Some(scratch.path()),
            local_user: Some("local"),
        };

        let plan = plan(&config, &env, no_hosts_stored).expect("the config is valid");

        let imported: Vec<_> = plan.candidates.iter().map(summary).collect();
        assert_eq!(
            imported,
            vec![
                (
                    "plain-box".to_owned(),
                    "plain.example.test".to_owned(),
                    2200,
                    "everyone".to_owned(),
                    plain_key().into_bytes(),
                ),
                (
                    "bare".to_owned(),
                    "bare".to_owned(),
                    DEFAULT_PORT,
                    "everyone".to_owned(),
                    plain_key().into_bytes(),
                ),
            ]
        );
        assert_eq!(
            plan.skipped,
            vec![
                SkippedHost {
                    alias: "Include".to_owned(),
                    reason: SkipReason::IncludeNotSupported,
                },
                SkippedHost {
                    alias: "Match".to_owned(),
                    reason: SkipReason::MatchNotSupported,
                },
                SkippedHost {
                    alias: "locked".to_owned(),
                    reason: SkipReason::PassphraseProtectedKey,
                },
                SkippedHost {
                    alias: "missing".to_owned(),
                    reason: SkipReason::KeyUnreadable,
                },
                SkippedHost {
                    alias: "bad alias".to_owned(),
                    reason: SkipReason::NoHostname,
                },
            ]
        );
    }

    #[test]
    fn a_host_already_stored_under_its_name_and_host_name_is_left_out() {
        let scratch = Scratch::new("present");
        let plain = scratch.write("key", &plain_key());
        let config = format!(
            "Host one\n  HostName one.example.test\n  IdentityFile {p}\nHost two\n  HostName two.example.test\n  IdentityFile {p}\n",
            p = plain.display()
        );
        let env = Environment {
            home: None,
            local_user: Some("local"),
        };
        let plan = plan(&config, &env, |alias, hostname| {
            alias == "one" && hostname == "one.example.test"
        })
        .expect("valid");
        let names: Vec<&str> = plan.candidates.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, vec!["two"]);
        assert!(plan.skipped.is_empty());
    }

    #[test]
    fn a_host_with_no_identity_file_tries_the_openssh_defaults_under_home() {
        let home = Scratch::new("defaults");
        home.write(".ssh/id_rsa", &encrypted_key());
        home.write(".ssh/id_ed25519", &plain_key());
        let config = "Host fallback\n  HostName fb.example.test\n  User unit\n";
        let env = Environment {
            home: Some(home.path()),
            local_user: None,
        };
        let plan = plan(config, &env, no_hosts_stored).expect("valid");
        assert_eq!(plan.candidates.len(), 1);
        assert_eq!(
            summary(&plan.candidates[0]).4,
            plain_key().into_bytes(),
            "id_ed25519 comes before id_rsa in the defaults"
        );
    }

    #[test]
    fn a_host_with_no_key_at_all_is_key_unreadable() {
        let empty_home = Scratch::new("no-keys");
        let config = "Host lonely\n  HostName lonely.example.test\n  User unit\n";
        let env = Environment {
            home: Some(empty_home.path()),
            local_user: None,
        };
        let plan = plan(config, &env, no_hosts_stored).expect("valid");
        assert!(plan.candidates.is_empty());
        assert_eq!(plan.skipped[0].reason, SkipReason::KeyUnreadable);
    }

    #[test]
    fn identity_files_are_tried_in_order_and_the_first_usable_key_wins() {
        let scratch = Scratch::new("order");
        let locked = scratch.write(".ssh/locked", &encrypted_key());
        let plain = scratch.write(".ssh/plain", &plain_key());
        let config = format!(
            "Host ordered\n  HostName o.example.test\n  User unit\n  IdentityFile ~/.ssh/absent\n  IdentityFile {}\n  IdentityFile {}\n",
            locked.display(),
            plain.display()
        );
        let env = Environment {
            home: Some(scratch.path()),
            local_user: None,
        };
        let plan = plan(&config, &env, no_hosts_stored).expect("valid");
        assert_eq!(summary(&plan.candidates[0]).4, plain_key().into_bytes());
    }

    #[test]
    fn a_relative_identity_file_is_read_from_the_ssh_folder_of_home() {
        let home = Scratch::new("relative");
        home.write(".ssh/work_key", &plain_key());
        let config = "Host rel\n  HostName r.example.test\n  User unit\n  IdentityFile work_key\n";
        let env = Environment {
            home: Some(home.path()),
            local_user: None,
        };
        let plan = plan(config, &env, no_hosts_stored).expect("valid");
        assert_eq!(plan.candidates.len(), 1);
        assert!(plan.skipped.is_empty());
    }

    #[test]
    fn a_tilde_identity_file_expands_to_the_home_directory() {
        let home = Scratch::new("tilde");
        home.write("keys/tilde", &plain_key());
        let config =
            "Host t\n  HostName t.example.test\n  User unit\n  IdentityFile ~/keys/tilde\n";
        let env = Environment {
            home: Some(home.path()),
            local_user: None,
        };
        let plan = plan(config, &env, no_hosts_stored).expect("valid");
        assert_eq!(plan.candidates.len(), 1);
    }

    #[test]
    fn a_directory_or_a_public_key_is_key_unreadable() {
        let scratch = Scratch::new("not-keys");
        let public = scratch.write("id.pub", PUBLIC_KEY_LINE);
        fs::create_dir_all(scratch.path().join("folder")).expect("a folder");
        let config = format!(
            "Host pub\n  HostName p.example.test\n  User u\n  IdentityFile {}\nHost dir\n  HostName d.example.test\n  User u\n  IdentityFile {}\n",
            public.display(),
            scratch.path().join("folder").display()
        );
        let env = Environment {
            home: None,
            local_user: None,
        };
        let plan = plan(&config, &env, no_hosts_stored).expect("valid");
        assert!(plan.candidates.is_empty());
        assert_eq!(
            plan.skipped,
            vec![
                SkippedHost {
                    alias: "pub".to_owned(),
                    reason: SkipReason::KeyUnreadable,
                },
                SkippedHost {
                    alias: "dir".to_owned(),
                    reason: SkipReason::KeyUnreadable,
                },
            ]
        );
    }

    #[test]
    fn an_invalid_port_fails_the_whole_plan_with_invalid_input() {
        let env = Environment {
            home: None,
            local_user: Some("local"),
        };
        let error = plan("Host a\n  Port 0\n", &env, no_hosts_stored)
            .err()
            .expect("a zero port is refused");
        assert_eq!(error.code(), ErrorCode::InvalidInput);
        assert_eq!(error.detail(), None);
    }

    #[test]
    fn a_host_without_a_user_fails_the_plan_when_no_local_user_is_known() {
        let scratch = Scratch::new("no-user");
        let plain = scratch.write("key", &plain_key());
        let config = format!(
            "Host nouser\n  HostName n.example.test\n  IdentityFile {}\n",
            plain.display()
        );
        let env = Environment {
            home: None,
            local_user: None,
        };
        let error = plan(&config, &env, no_hosts_stored)
            .err()
            .expect("no user name is known");
        assert_eq!(error.code(), ErrorCode::InvalidInput);
    }

    #[test]
    fn config_path_defaults_to_the_ssh_config_of_home_and_refuses_a_bad_path() {
        let home = Path::new("/home/unit");
        assert_eq!(
            config_path(None, Some(home)).expect("a home exists"),
            PathBuf::from("/home/unit/.ssh/config")
        );
        assert_eq!(
            config_path(None, None).expect_err("no home").code(),
            ErrorCode::NotFound
        );
        assert_eq!(
            config_path(Some(""), Some(home)).expect_err("empty").code(),
            ErrorCode::InvalidInput
        );
        assert_eq!(
            config_path(Some("a\0b"), Some(home))
                .expect_err("NUL")
                .code(),
            ErrorCode::InvalidInput
        );
        assert_eq!(
            config_path(Some("/etc/ssh/custom"), Some(home)).expect("used as given"),
            PathBuf::from("/etc/ssh/custom")
        );
    }

    #[test]
    fn a_missing_config_file_is_not_found_and_a_folder_is_invalid_input() {
        let scratch = Scratch::new("read");
        assert_eq!(
            read_config(&scratch.path().join("absent"))
                .expect_err("no file")
                .code(),
            ErrorCode::NotFound
        );
        assert_eq!(
            read_config(scratch.path()).expect_err("a folder").code(),
            ErrorCode::InvalidInput
        );
    }
}
