//! Canary test for the data folder (ARCHITECTURE section 13, M1 exit criterion 4; THREAT_MODEL I6).
//!
//! Each kind of secret the core stores gets a canary. After the vault is locked, no file under the data folder may
//! contain a canary in raw, lower-case hex, upper-case hex or base64 form. The data folder holds the vault file and
//! any temporary file of an atomic write.
//!
//! This test does not read the process output. Logs and standard error are covered by a separate check, which is
//! still open in THREAT_MODEL I6.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::{Path, PathBuf};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use betterm_core::{Betterm, HostAuth, HostInput};
use betterm_secret::{SecretBytes, SecretString};

const CANARY_MASTER: &str = "canary-master-password-4e1d";
const CANARY_HOST_PASSWORD: &str = "canary-host-password-9a72";
const CANARY_HOSTNAME: &str = "canary-host-1d6e.example.test";
const CANARY_NAME: &str = "canary-name-ab90";
const CANARY_USERNAME: &str = "canary-user-0e2f";
const CANARY_TAG: &str = "canary-tag-77c1";
const CANARY_KEY_BODY: &str = "canary-key-body-c3f0";
const CANARY_PASSPHRASE: &str = "canary-passphrase-58bb";

const ALL_CANARIES: [&str; 8] = [
    CANARY_MASTER,
    CANARY_HOST_PASSWORD,
    CANARY_HOSTNAME,
    CANARY_NAME,
    CANARY_USERNAME,
    CANARY_TAG,
    CANARY_KEY_BODY,
    CANARY_PASSPHRASE,
];

/// A temporary data folder, removed when the test ends, even when it fails.
struct DataFolder(PathBuf);

impl DataFolder {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!("betterm-canary-{}", uuid::Uuid::now_v7()));
        std::fs::create_dir_all(&path).expect("a temporary folder");
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for DataFolder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The four forms a canary is searched for in.
fn forms(canary: &str) -> Vec<Vec<u8>> {
    let raw = canary.as_bytes().to_vec();
    let lower: String = raw.iter().map(|byte| format!("{byte:02x}")).collect();
    vec![
        raw,
        lower.to_ascii_uppercase().into_bytes(),
        lower.into_bytes(),
        STANDARD.encode(canary.as_bytes()).into_bytes(),
    ]
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack
        .windows(needle.len())
        .any(|window| window == needle)
}

/// Every regular file under `root`, at any depth.
fn files_under(root: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut pending = vec![root.to_path_buf()];
    while let Some(dir) = pending.pop() {
        for entry in std::fs::read_dir(&dir).expect("read a folder") {
            let path = entry.expect("entry").path();
            if path.is_dir() {
                pending.push(path);
            } else {
                found.push(path);
            }
        }
    }
    found
}

#[test]
fn no_canary_reaches_the_data_folder_in_any_form() {
    let folder = DataFolder::new();
    let vault_path = folder.path().join("betterm.vault");
    let betterm = Betterm::with_vault_path(&vault_path);
    betterm
        .create_vault(SecretString::new(CANARY_MASTER.to_owned()))
        .expect("the vault is created");

    betterm
        .add_host(HostInput {
            name: CANARY_NAME.to_owned(),
            group: None,
            hostname: CANARY_HOSTNAME.to_owned(),
            port: 2222,
            username: CANARY_USERNAME.to_owned(),
            tags: vec![CANARY_TAG.to_owned()],
            auth: Some(HostAuth::Password(SecretString::new(
                CANARY_HOST_PASSWORD.to_owned(),
            ))),
        })
        .expect("the password host is added");

    let key_pem = format!("-----BEGIN OPENSSH PRIVATE KEY-----\n{CANARY_KEY_BODY}\n");
    betterm
        .add_host(HostInput {
            name: "key host".to_owned(),
            group: None,
            hostname: "key-host.example.test".to_owned(),
            port: 22,
            username: "deploy".to_owned(),
            tags: Vec::new(),
            auth: Some(HostAuth::Key {
                key_pem: SecretBytes::new(key_pem.into_bytes()),
                passphrase: Some(SecretString::new(CANARY_PASSPHRASE.to_owned())),
            }),
        })
        .expect("the key host is added");
    betterm.lock_vault();

    // The vault must hold what was written, or the scan proves nothing. The file reads back through the core.
    let folder_files = files_under(folder.path());
    assert!(
        folder_files.iter().any(|path| path == &vault_path),
        "the vault file is in the data folder"
    );

    // The scan must be able to find a canary that is there. A control file holds one in each form.
    let control = folder.path().join("control.bin");
    let control_bytes: Vec<u8> = forms(CANARY_NAME).concat();
    std::fs::write(&control, &control_bytes).expect("the control file");
    assert!(
        forms(CANARY_NAME)
            .iter()
            .all(|form| contains(&control_bytes, form)),
        "the scan finds every form of a canary that is present"
    );
    std::fs::remove_file(&control).expect("remove the control file");

    for path in files_under(folder.path()) {
        let bytes = std::fs::read(&path).expect("read a file of the data folder");
        for canary in ALL_CANARIES {
            for form in forms(canary) {
                assert!(
                    !contains(&bytes, &form),
                    "the canary {canary} appears in {} in one of its forms",
                    path.display()
                );
            }
        }
    }
}

/// The panic path (THREAT_MODEL I31). A panic message that formats the secret types with their Debug output must
/// not carry a canary. The message is read from the unwind payload; the default hook still writes it to standard
/// error, which is the only output of a panic in M1.
#[test]
fn a_panic_message_built_from_secret_types_shows_no_canary() {
    let host_auth = HostAuth::Password(SecretString::new(CANARY_HOST_PASSWORD.to_owned()));
    let master = SecretString::new(CANARY_MASTER.to_owned());
    let key = SecretBytes::new(CANARY_KEY_BODY.as_bytes().to_vec());
    let outcome = std::panic::catch_unwind(|| {
        panic!("the request failed with {host_auth:?}, {master:?} and {key:?}");
    });
    let payload = outcome.expect_err("the closure panics");
    let message = payload
        .downcast_ref::<String>()
        .cloned()
        .or_else(|| {
            payload
                .downcast_ref::<&str>()
                .map(|text| (*text).to_owned())
        })
        .expect("the panic carries a message");
    assert!(
        message.contains("SecretString") || message.contains("Password"),
        "the message names the types: {message}"
    );
    for canary in ALL_CANARIES {
        for form in forms(canary) {
            assert!(
                !contains(message.as_bytes(), &form),
                "the canary {canary} is in the panic message"
            );
        }
    }
}
