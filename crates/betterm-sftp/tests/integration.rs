//! Integration tests against a local OpenSSH server with the SFTP subsystem.
//!
//! The tests are ignored by default. `scripts/ssh-integration.sh` starts the fixture, sets the environment
//! variables that these tests read, and runs them with `--ignored`. The fixture user is throwaway, and its
//! credentials appear only in that script.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use betterm_secret::SecretString;
use betterm_sftp::{EntryKind, SftpClient, SftpEntry, SftpError};
use betterm_ssh::{ConnectOptions, Credentials, HostKey, HostKeyStatus, HostKeyVerifier, SshError};

/// The fixture listens on loopback only (`ListenAddress 127.0.0.1` in the script).
const HOST: &str = "127.0.0.1";
/// The message the ignored tests need when the fixture is missing.
const SETUP_HINT: &str =
    "run scripts/ssh-integration.sh, which starts the fixture and sets these variables";
/// The limit of a transfer, which the script's fixture does not change.
const TRANSFER_LIMIT: u64 = 100 * 1024 * 1024;

/// The fixture settings, read from the environment.
struct Fixture {
    port: u16,
    user: String,
    password: String,
    home: String,
}

fn env_var(name: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| panic!("{name} is not set; {SETUP_HINT}"))
}

fn fixture() -> Fixture {
    Fixture {
        port: env_var("BETTERM_TEST_SSH_PORT")
            .parse()
            .expect("BETTERM_TEST_SSH_PORT is a port number"),
        user: env_var("BETTERM_TEST_USER"),
        password: env_var("BETTERM_TEST_PASSWORD"),
        home: env_var("BETTERM_TEST_HOME"),
    }
}

fn options(fx: &Fixture, password: &str) -> ConnectOptions {
    ConnectOptions::new(
        HOST,
        fx.port,
        fx.user.clone(),
        Credentials::Password(SecretString::new(password.to_owned())),
    )
}

/// An in-memory known-hosts store for one host and port. It records the last key that the handshake presented.
#[derive(Default)]
struct KnownHosts {
    stored: Mutex<Option<HostKey>>,
    last_seen: Mutex<Option<HostKey>>,
}

impl KnownHosts {
    fn with_stored(key: Option<HostKey>) -> Arc<Self> {
        Arc::new(Self {
            stored: Mutex::new(key),
            last_seen: Mutex::new(None),
        })
    }

    fn last_seen(&self) -> HostKey {
        self.last_seen
            .lock()
            .unwrap()
            .clone()
            .expect("the handshake presented a host key")
    }
}

impl HostKeyVerifier for KnownHosts {
    fn verify(&self, _host: &str, _port: u16, presented: &HostKey) -> HostKeyStatus {
        *self.last_seen.lock().unwrap() = Some(presented.clone());
        let stored = self.stored.lock().unwrap().clone();
        match stored {
            None => HostKeyStatus::Unknown {
                fingerprint: presented.fingerprint().to_owned(),
            },
            Some(key) if key == *presented => HostKeyStatus::Trusted,
            Some(key) => HostKeyStatus::Changed {
                expected_fingerprint: key.fingerprint().to_owned(),
            },
        }
    }
}

/// Connects with a trusted host key. The first attempt stops at the unknown key, which teaches the store the key,
/// and the second attempt connects with the key trusted.
async fn connect(fx: &Fixture) -> SftpClient {
    let learning = KnownHosts::with_stored(None);
    let first = SftpClient::connect(options(fx, &fx.password), learning.clone()).await;
    match first {
        Err(SftpError::Ssh(SshError::HostKeyUnknown { .. })) => {}
        other => panic!("the first connect must stop at the unknown host key, got {other:?}"),
    }
    let trusted = KnownHosts::with_stored(Some(learning.last_seen()));
    SftpClient::connect(options(fx, &fx.password), trusted)
        .await
        .expect("the connect with a trusted host key succeeds")
}

/// A name that no earlier run used, built from the process id and the time.
fn unique(prefix: &str) -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("the clock is after the epoch")
        .as_nanos();
    format!("{prefix}-{}-{nanos}", std::process::id())
}

/// Makes a folder under the login folder for one test, and returns its path.
async fn scratch_folder(client: &SftpClient, fx: &Fixture, prefix: &str) -> String {
    let path = format!("{}/{}", fx.home, unique(prefix));
    client
        .mkdir(&path)
        .await
        .expect("the scratch folder is created");
    path
}

/// A local file in the test target folder, which `cargo test` creates for integration tests.
fn local_path(name: &str) -> PathBuf {
    Path::new(env!("CARGO_TARGET_TMPDIR")).join(unique(name))
}

/// Writes `size` bytes whose value depends on the offset, so a moved or dropped chunk changes the content.
fn write_offset_pattern(path: &Path, size: u64) {
    use std::io::Write;
    let mut file = std::fs::File::create(path).expect("the local file is created");
    let mut chunk = vec![0u8; 1 << 20];
    let mut written = 0u64;
    while written < size {
        let len = (size - written).min(chunk.len() as u64) as usize;
        for (i, byte) in chunk[..len].iter_mut().enumerate() {
            let offset = written + i as u64;
            *byte = (offset ^ (offset >> 8) ^ (offset >> 16)) as u8;
        }
        file.write_all(&chunk[..len]).expect("a chunk is written");
        written += len as u64;
    }
}

/// Compares two files of `size` bytes one megabyte at a time. A failure names the offset, not the paths.
fn assert_same_bytes(a: &Path, b: &Path, size: u64) {
    use std::io::Read;
    let mut left = std::fs::File::open(a).expect("the first file opens");
    let mut right = std::fs::File::open(b).expect("the second file opens");
    assert_eq!(
        right.metadata().expect("the metadata is read").len(),
        size,
        "the downloaded file has the uploaded size"
    );
    let mut left_chunk = vec![0u8; 1 << 20];
    let mut right_chunk = vec![0u8; 1 << 20];
    let mut compared = 0u64;
    while compared < size {
        let len = (size - compared).min(left_chunk.len() as u64) as usize;
        left.read_exact(&mut left_chunk[..len])
            .expect("the first file reads");
        right
            .read_exact(&mut right_chunk[..len])
            .expect("the second file reads");
        assert!(
            left_chunk[..len] == right_chunk[..len],
            "the content differs at offset {compared}"
        );
        compared += len as u64;
    }
}

/// Bytes that span several transfer buffers and do not repeat in short runs.
fn sample_bytes(len: usize) -> Vec<u8> {
    let mut state: u32 = 0x9e37_79b9;
    (0..len)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            (state & 0xff) as u8
        })
        .collect()
}

/// Uploads `bytes` as the file `name` in `folder`, through a local file in the test target folder.
async fn put(client: &SftpClient, folder: &str, name: &str, bytes: &[u8]) {
    let source = local_path("put-source");
    std::fs::write(&source, bytes).expect("the local source is written");
    client
        .upload(source.to_str().unwrap(), &format!("{folder}/{name}"))
        .await
        .expect("the test file is uploaded");
}

fn entry<'a>(entries: &'a [SftpEntry], name: &str) -> &'a SftpEntry {
    entries
        .iter()
        .find(|entry| entry.name == name)
        .unwrap_or_else(|| panic!("the listing has no entry {name:?}"))
}

#[tokio::test]
#[ignore = "needs the OpenSSH fixture; run scripts/ssh-integration.sh"]
async fn home_is_the_login_folder() {
    let fx = fixture();
    let client = connect(&fx).await;
    assert_eq!(client.home().await.expect("home succeeds"), fx.home);
    client.close().await.expect("close succeeds");
}

#[tokio::test]
#[ignore = "needs the OpenSSH fixture; run scripts/ssh-integration.sh"]
async fn list_reports_names_kinds_and_sizes() {
    let fx = fixture();
    let client = connect(&fx).await;
    let folder = scratch_folder(&client, &fx, "list").await;
    put(&client, &folder, "notes.txt", b"twelve bytes").await;
    client
        .mkdir(&format!("{folder}/sub"))
        .await
        .expect("mkdir succeeds");

    let entries = client.list(&folder).await.expect("list succeeds");
    assert_eq!(
        entries.len(),
        2,
        "the listing holds the file and the folder only"
    );

    let file = entry(&entries, "notes.txt");
    assert_eq!(file.kind, EntryKind::File);
    assert_eq!(file.size, Some(12));
    assert_eq!(file.path, format!("{folder}/notes.txt"));
    assert!(
        file.modified_ms.is_some(),
        "the server reports a modification time"
    );

    let dir = entry(&entries, "sub");
    assert_eq!(dir.kind, EntryKind::Dir);
    assert_eq!(dir.path, format!("{folder}/sub"));

    // Names come out sorted by their bytes.
    let names: Vec<&str> = entries.iter().map(|entry| entry.name.as_str()).collect();
    assert_eq!(names, vec!["notes.txt", "sub"]);

    cleanup(&client, &folder).await;
    client.close().await.expect("close succeeds");
}

#[tokio::test]
#[ignore = "needs the OpenSSH fixture; run scripts/ssh-integration.sh"]
async fn mkdir_creates_a_folder_and_refuses_an_existing_one() {
    let fx = fixture();
    let client = connect(&fx).await;
    let folder = scratch_folder(&client, &fx, "mkdir").await;

    let entries = client.list(&folder).await.expect("list succeeds");
    assert!(entries.is_empty(), "the new folder is empty");
    assert_eq!(
        client.mkdir(&folder).await,
        Err(SftpError::PathExists),
        "a second mkdir of the same path is refused"
    );

    cleanup(&client, &folder).await;
    client.close().await.expect("close succeeds");
}

#[tokio::test]
#[ignore = "needs the OpenSSH fixture; run scripts/ssh-integration.sh"]
async fn upload_then_download_gives_the_same_bytes() {
    let fx = fixture();
    let client = connect(&fx).await;
    let folder = scratch_folder(&client, &fx, "transfer").await;
    // 200 KiB spans several 64 KiB transfer buffers.
    let original = sample_bytes(200 * 1024);
    let source = local_path("upload-source");
    std::fs::write(&source, &original).expect("the local source is written");
    let remote = format!("{folder}/payload.bin");

    client
        .upload(source.to_str().unwrap(), &remote)
        .await
        .expect("upload succeeds");
    let listed = client.list(&folder).await.expect("list succeeds");
    assert_eq!(
        entry(&listed, "payload.bin").size,
        Some(original.len() as u64)
    );

    let target = local_path("download-target");
    client
        .download(&remote, target.to_str().unwrap())
        .await
        .expect("download succeeds");
    let downloaded = std::fs::read(&target).expect("the local target is readable");
    assert_eq!(
        downloaded, original,
        "the downloaded bytes equal the uploaded bytes"
    );
    assert!(
        !partial_file(&target).exists(),
        "a finished download leaves no partial file"
    );

    cleanup(&client, &folder).await;
    client.close().await.expect("close succeeds");
}

#[tokio::test]
#[ignore = "needs the OpenSSH fixture; run scripts/ssh-integration.sh"]
async fn rename_moves_a_file_and_refuses_to_replace_one() {
    let fx = fixture();
    let client = connect(&fx).await;
    let folder = scratch_folder(&client, &fx, "rename").await;
    put(&client, &folder, "a.txt", b"a").await;
    put(&client, &folder, "b.txt", b"b").await;

    assert_eq!(
        client
            .rename(&format!("{folder}/a.txt"), &format!("{folder}/b.txt"))
            .await,
        Err(SftpError::PathExists),
        "a rename onto an existing name is refused"
    );
    client
        .rename(&format!("{folder}/a.txt"), &format!("{folder}/c.txt"))
        .await
        .expect("rename to a free name succeeds");

    let names: Vec<String> = client
        .list(&folder)
        .await
        .expect("list succeeds")
        .into_iter()
        .map(|entry| entry.name)
        .collect();
    assert_eq!(names, vec!["b.txt".to_owned(), "c.txt".to_owned()]);

    cleanup(&client, &folder).await;
    client.close().await.expect("close succeeds");
}

#[tokio::test]
#[ignore = "needs the OpenSSH fixture; run scripts/ssh-integration.sh"]
async fn remove_deletes_a_file() {
    let fx = fixture();
    let client = connect(&fx).await;
    let folder = scratch_folder(&client, &fx, "remove-file").await;
    put(&client, &folder, "gone.txt", b"bye").await;

    client
        .remove(&format!("{folder}/gone.txt"), false)
        .await
        .expect("remove succeeds");
    assert!(
        client
            .list(&folder)
            .await
            .expect("list succeeds")
            .is_empty()
    );

    cleanup(&client, &folder).await;
    client.close().await.expect("close succeeds");
}

#[tokio::test]
#[ignore = "needs the OpenSSH fixture; run scripts/ssh-integration.sh"]
async fn remove_deletes_an_empty_folder() {
    let fx = fixture();
    let client = connect(&fx).await;
    let folder = scratch_folder(&client, &fx, "remove-dir").await;
    let child = format!("{folder}/empty");
    client.mkdir(&child).await.expect("mkdir succeeds");

    client.remove(&child, true).await.expect("remove succeeds");
    assert!(
        client
            .list(&folder)
            .await
            .expect("list succeeds")
            .is_empty()
    );

    cleanup(&client, &folder).await;
    client.close().await.expect("close succeeds");
}

#[tokio::test]
#[ignore = "needs the OpenSSH fixture; run scripts/ssh-integration.sh"]
async fn writing_where_the_user_has_no_permission_is_permission_denied() {
    let fx = fixture();
    let client = connect(&fx).await;
    // The login user cannot write to the root folder.
    let denied = format!("/{}", unique("bm-sftp-denied"));
    assert_eq!(
        client.mkdir(&denied).await,
        Err(SftpError::PermissionDenied)
    );
    client.close().await.expect("close succeeds");
}

#[tokio::test]
#[ignore = "needs the OpenSSH fixture; run scripts/ssh-integration.sh"]
async fn missing_paths_are_not_found() {
    let fx = fixture();
    let client = connect(&fx).await;
    let folder = scratch_folder(&client, &fx, "missing").await;
    let absent = format!("{folder}/absent");

    assert_eq!(client.list(&absent).await, Err(SftpError::NotFound));
    assert_eq!(
        client.remove(&absent, false).await,
        Err(SftpError::NotFound)
    );
    assert_eq!(
        client.rename(&absent, &format!("{folder}/other")).await,
        Err(SftpError::NotFound)
    );
    assert_eq!(
        client
            .download(&absent, local_path("missing").to_str().unwrap())
            .await,
        Err(SftpError::NotFound)
    );
    assert_eq!(
        client
            .upload(local_path("no-such-local-file").to_str().unwrap(), &absent)
            .await,
        Err(SftpError::NotFound)
    );

    cleanup(&client, &folder).await;
    client.close().await.expect("close succeeds");
}

#[tokio::test]
#[ignore = "needs the OpenSSH fixture; run scripts/ssh-integration.sh"]
async fn an_oversized_upload_is_refused_before_the_remote_file_exists() {
    let fx = fixture();
    let client = connect(&fx).await;
    let folder = scratch_folder(&client, &fx, "oversized").await;
    // A sparse file takes no disk space, but its length is above the limit.
    let source = local_path("oversized-source");
    let file = std::fs::File::create(&source).expect("the local file is created");
    file.set_len(TRANSFER_LIMIT + 1).expect("the length is set");
    drop(file);
    let remote = format!("{folder}/too-big.bin");

    let outcome = client
        .upload(source.to_str().unwrap(), &remote)
        .await
        .expect_err("the upload is refused");
    assert!(matches!(outcome, SftpError::Failed(_)), "got {outcome:?}");
    assert!(
        !outcome.to_string().contains("too-big"),
        "the message names no path"
    );
    assert!(
        client
            .list(&folder)
            .await
            .expect("list succeeds")
            .is_empty(),
        "no remote file was created"
    );

    cleanup(&client, &folder).await;
    client.close().await.expect("close succeeds");
}

#[tokio::test]
#[ignore = "needs the OpenSSH fixture; run scripts/ssh-integration.sh"]
async fn a_file_at_the_limit_round_trips_with_matching_content() {
    let fx = fixture();
    let client = connect(&fx).await;
    let folder = scratch_folder(&client, &fx, "limit").await;
    let source = local_path("limit-source");
    write_offset_pattern(&source, TRANSFER_LIMIT);
    let remote = format!("{folder}/at-the-limit.bin");

    client
        .upload(source.to_str().unwrap(), &remote)
        .await
        .expect("a file of the limit size uploads");
    let back = local_path("limit-back");
    client
        .download(&remote, back.to_str().unwrap())
        .await
        .expect("a file of the limit size downloads");
    assert_same_bytes(&source, &back, TRANSFER_LIMIT);

    cleanup(&client, &folder).await;
    client.close().await.expect("close succeeds");
    std::fs::remove_file(&source).expect("the source is removed");
    std::fs::remove_file(&back).expect("the copy is removed");
}

#[tokio::test]
#[ignore = "needs the OpenSSH fixture; run scripts/ssh-integration.sh"]
async fn operations_after_close_are_closed() {
    let fx = fixture();
    let client = connect(&fx).await;
    client.close().await.expect("close succeeds");
    client.close().await.expect("a second close succeeds");
    assert_eq!(client.home().await, Err(SftpError::Closed));
    assert_eq!(client.list(".").await, Err(SftpError::Closed));
}

#[tokio::test]
#[ignore = "needs the OpenSSH fixture; run scripts/ssh-integration.sh"]
async fn an_unknown_host_key_stops_before_the_sftp_subsystem() {
    let fx = fixture();
    let store = KnownHosts::with_stored(None);
    let result = SftpClient::connect(options(&fx, &fx.password), store.clone()).await;
    match result {
        Err(SftpError::Ssh(SshError::HostKeyUnknown { fingerprint })) => {
            assert_eq!(fingerprint, store.last_seen().fingerprint());
        }
        other => panic!("expected HostKeyUnknown, got {other:?}"),
    }
}

#[tokio::test]
#[ignore = "needs the OpenSSH fixture; run scripts/ssh-integration.sh"]
async fn a_wrong_password_is_auth_failed() {
    let fx = fixture();
    let learning = KnownHosts::with_stored(None);
    let _ = SftpClient::connect(options(&fx, &fx.password), learning.clone()).await;
    let trusted = KnownHosts::with_stored(Some(learning.last_seen()));
    let result = SftpClient::connect(options(&fx, "not-the-fixture-password"), trusted).await;
    match result {
        Err(SftpError::Ssh(SshError::AuthFailed)) => {}
        other => panic!("expected AuthFailed, got {other:?}"),
    }
}

/// The local partial file that a download writes first.
fn partial_file(target: &Path) -> PathBuf {
    let mut name = target.as_os_str().to_owned();
    name.push(".betterm-part");
    PathBuf::from(name)
}

/// Removes the files of a scratch folder and then the folder. Failures here do not fail a test.
async fn cleanup(client: &SftpClient, folder: &str) {
    if let Ok(entries) = client.list(folder).await {
        for entry in entries {
            let _ = client
                .remove(&entry.path, entry.kind == EntryKind::Dir)
                .await;
        }
    }
    let _ = client.remove(folder, true).await;
}
