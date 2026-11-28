//! Integration tests against a local OpenSSH server.
//!
//! The tests are ignored by default. `scripts/ssh-integration.sh` starts the fixture, sets the environment
//! variables that these tests read, and runs them with `--ignored`. The fixture user is throwaway, and its
//! credentials appear only in that script.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::{Arc, Mutex};
use std::time::Duration;

use betterm_secret::{SecretBytes, SecretString};
use betterm_ssh::{
    CloseReason, ConnectOptions, Credentials, HostKey, HostKeyStatus, HostKeyVerifier,
    SessionEvent, SshConnection, SshError,
};
use russh::keys::ssh_key;
use tokio::sync::mpsc;

/// The fixture listens on loopback only (`ListenAddress 127.0.0.1` in the script).
const HOST: &str = "127.0.0.1";
/// No single wait in these tests may exceed this.
const EVENT_TIMEOUT: Duration = Duration::from_secs(10);
/// The message the ignored tests need when the fixture is missing.
const SETUP_HINT: &str =
    "run scripts/ssh-integration.sh, which starts the fixture and sets these variables";

/// The fixture settings, read from the environment.
struct Fixture {
    port: u16,
    user: String,
    password: String,
    key_path: String,
    encrypted_key_path: String,
    unauthorized_key_path: String,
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
        key_path: env_var("BETTERM_TEST_KEY_PATH"),
        encrypted_key_path: env_var("BETTERM_TEST_ENC_KEY_PATH"),
        unauthorized_key_path: env_var("BETTERM_TEST_UNAUTH_KEY_PATH"),
    }
}

fn password_options(fx: &Fixture, password: &str) -> ConnectOptions {
    ConnectOptions::new(
        HOST,
        fx.port,
        fx.user.clone(),
        Credentials::Password(SecretString::new(password.to_owned())),
    )
}

/// The passphrase of the encrypted test key. It is a secret from the moment it is read.
fn key_passphrase() -> SecretString {
    SecretString::new(env_var("BETTERM_TEST_KEY_PASSPHRASE"))
}

/// Options that log in with the private key at `key_path`. An encrypted key needs `passphrase`.
fn key_options_at(
    fx: &Fixture,
    key_path: &str,
    passphrase: Option<SecretString>,
) -> ConnectOptions {
    let pem = std::fs::read(key_path).expect("the test private key is readable");
    ConnectOptions::new(
        HOST,
        fx.port,
        fx.user.clone(),
        Credentials::PrivateKey {
            pem: SecretBytes::new(pem),
            passphrase,
        },
    )
}

fn key_options(fx: &Fixture) -> ConnectOptions {
    key_options_at(fx, &fx.key_path, None)
}

/// The fixture's client public key, read as a host key. It differs from the server's host key, so it stands in
/// for a stored key that has changed.
fn other_key_as_host_key(fx: &Fixture) -> HostKey {
    let line = std::fs::read_to_string(format!("{}.pub", fx.key_path))
        .expect("the test public key is readable");
    let key = ssh_key::PublicKey::from_openssh(line.trim()).expect("the test public key parses");
    let blob = key.to_bytes().expect("the test public key encodes");
    HostKey::from_wire(key.algorithm().as_str(), &blob).expect("a valid host key")
}

/// An in-memory known-hosts store for one host and port. It records the last key the handshake presented.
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

    fn trust(&self, key: HostKey) {
        *self.stored.lock().unwrap() = Some(key);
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

/// Learns the server's host key with one connect that stops at the unknown key, then trusts that key.
async fn trusted_store(fx: &Fixture) -> Arc<KnownHosts> {
    let store = KnownHosts::with_stored(None);
    let first = SshConnection::connect(password_options(fx, &fx.password), store.clone()).await;
    match first {
        Err(SshError::HostKeyUnknown { .. }) => {}
        other => panic!("the first connect must stop at the unknown host key, got {other:?}"),
    }
    store.trust(store.last_seen());
    store
}

/// Reads output until `marker` appears, and returns everything read so far. Fails on `Closed` and on timeout.
async fn output_until(events: &mut mpsc::Receiver<SessionEvent>, marker: &str) -> String {
    let mut collected: Vec<u8> = Vec::new();
    let read = async {
        while let Some(event) = events.recv().await {
            match event {
                SessionEvent::Output(bytes) => {
                    collected.extend_from_slice(&bytes);
                    if String::from_utf8_lossy(&collected).contains(marker) {
                        return true;
                    }
                }
                SessionEvent::Closed(reason) => panic!("the shell closed early: {reason:?}"),
            }
        }
        false
    };
    let found = tokio::time::timeout(EVENT_TIMEOUT, read)
        .await
        .expect("timed out waiting for shell output");
    assert!(found, "the event stream ended before the marker arrived");
    String::from_utf8_lossy(&collected).into_owned()
}

/// Drains events until the shell reports `Closed`, and returns the reason.
async fn closed_reason(events: &mut mpsc::Receiver<SessionEvent>) -> CloseReason {
    let read = async {
        while let Some(event) = events.recv().await {
            if let SessionEvent::Closed(reason) = event {
                return Some(reason);
            }
        }
        None
    };
    tokio::time::timeout(EVENT_TIMEOUT, read)
        .await
        .expect("timed out waiting for the shell to close")
        .expect("the stream ended without a Closed event")
}

#[tokio::test]
#[ignore = "needs the OpenSSH fixture; run scripts/ssh-integration.sh"]
async fn password_login_succeeds_with_a_trusted_host_key() {
    let fx = fixture();
    let store = trusted_store(&fx).await;
    let connection = SshConnection::connect(password_options(&fx, &fx.password), store)
        .await
        .expect("password login succeeds");
    let (shell, _events) = connection
        .open_shell(80, 24)
        .await
        .expect("the shell opens");
    shell.close().await.expect("close succeeds");
}

#[tokio::test]
#[ignore = "needs the OpenSSH fixture; run scripts/ssh-integration.sh"]
async fn key_login_succeeds_with_a_trusted_host_key() {
    let fx = fixture();
    let store = trusted_store(&fx).await;
    let connection = SshConnection::connect(key_options(&fx), store)
        .await
        .expect("key login succeeds");
    let (shell, _events) = connection
        .open_shell(80, 24)
        .await
        .expect("the shell opens");
    shell.close().await.expect("close succeeds");
}

#[tokio::test]
#[ignore = "needs the OpenSSH fixture; run scripts/ssh-integration.sh"]
async fn wrong_password_is_auth_failed() {
    let fx = fixture();
    let store = trusted_store(&fx).await;
    let result =
        SshConnection::connect(password_options(&fx, "not-the-fixture-password"), store).await;
    match result {
        Err(SshError::AuthFailed) => {}
        other => panic!("expected AuthFailed, got {other:?}"),
    }
}

#[tokio::test]
#[ignore = "needs the OpenSSH fixture; run scripts/ssh-integration.sh"]
async fn unknown_host_key_reports_a_fingerprint() {
    let fx = fixture();
    let store = KnownHosts::with_stored(None);
    let result = SshConnection::connect(password_options(&fx, &fx.password), store.clone()).await;
    let fingerprint = match result {
        Err(SshError::HostKeyUnknown { fingerprint }) => fingerprint,
        other => panic!("expected HostKeyUnknown, got {other:?}"),
    };
    assert!(
        fingerprint.starts_with("SHA256:"),
        "the fingerprint has the OpenSSH form"
    );
    assert_eq!(fingerprint, store.last_seen().fingerprint());
}

#[tokio::test]
#[ignore = "needs the OpenSSH fixture; run scripts/ssh-integration.sh"]
async fn changed_host_key_is_a_hard_block() {
    let fx = fixture();
    let store = KnownHosts::with_stored(Some(other_key_as_host_key(&fx)));
    let result = SshConnection::connect(password_options(&fx, &fx.password), store.clone()).await;
    let fingerprint = match result {
        Err(SshError::HostKeyChanged { fingerprint }) => fingerprint,
        other => panic!("expected HostKeyChanged, got {other:?}"),
    };
    assert_eq!(fingerprint, store.last_seen().fingerprint());
}

#[tokio::test]
#[ignore = "needs the OpenSSH fixture; run scripts/ssh-integration.sh"]
async fn shell_command_output_arrives_as_output_events() {
    let fx = fixture();
    let store = trusted_store(&fx).await;
    let connection = SshConnection::connect(password_options(&fx, &fx.password), store)
        .await
        .expect("password login succeeds");
    let (shell, mut events) = connection
        .open_shell(80, 24)
        .await
        .expect("the shell opens");
    // The PTY echoes the typed line, which contains "$((6*7))" and not "42", so the marker only appears when the
    // shell has run the command.
    shell
        .write(b"echo bm$((6*7))end\n")
        .await
        .expect("write succeeds");
    let output = output_until(&mut events, "bm42end").await;
    assert!(output.contains("bm42end"));
    shell.close().await.expect("close succeeds");
}

#[tokio::test]
#[ignore = "needs the OpenSSH fixture; run scripts/ssh-integration.sh"]
async fn resize_succeeds_and_the_pty_reports_the_new_size() {
    let fx = fixture();
    let store = trusted_store(&fx).await;
    let connection = SshConnection::connect(password_options(&fx, &fx.password), store)
        .await
        .expect("password login succeeds");
    let (shell, mut events) = connection
        .open_shell(80, 24)
        .await
        .expect("the shell opens");
    shell.resize(120, 40).await.expect("resize succeeds");
    // `stty size` prints "rows columns", so the marker is "40 120".
    shell.write(b"stty size\n").await.expect("write succeeds");
    let output = output_until(&mut events, "40 120").await;
    assert!(output.contains("40 120"));
    shell.close().await.expect("close succeeds");
}

#[tokio::test]
#[ignore = "needs the OpenSSH fixture; run scripts/ssh-integration.sh"]
async fn exit_status_is_reported_when_the_shell_exits() {
    let fx = fixture();
    let store = trusted_store(&fx).await;
    let connection = SshConnection::connect(password_options(&fx, &fx.password), store)
        .await
        .expect("password login succeeds");
    let (shell, mut events) = connection
        .open_shell(80, 24)
        .await
        .expect("the shell opens");
    shell.write(b"exit 3\n").await.expect("write succeeds");
    assert_eq!(
        closed_reason(&mut events).await,
        CloseReason::Exited { status: Some(3) }
    );
}

#[tokio::test]
#[ignore = "needs the OpenSSH fixture; run scripts/ssh-integration.sh"]
async fn close_ends_the_shell_and_later_writes_fail() {
    let fx = fixture();
    let store = trusted_store(&fx).await;
    let connection = SshConnection::connect(password_options(&fx, &fx.password), store)
        .await
        .expect("password login succeeds");
    let (shell, mut events) = connection
        .open_shell(80, 24)
        .await
        .expect("the shell opens");
    shell.close().await.expect("close succeeds");
    assert_eq!(closed_reason(&mut events).await, CloseReason::Requested);
    assert_eq!(shell.write(b"late\n").await, Err(SshError::Closed));
}

#[tokio::test]
#[ignore = "needs the OpenSSH fixture; run scripts/ssh-integration.sh"]
async fn zero_size_is_refused_before_the_shell_opens() {
    let fx = fixture();
    let store = trusted_store(&fx).await;
    let connection = SshConnection::connect(password_options(&fx, &fx.password), store)
        .await
        .expect("password login succeeds");
    match connection.open_shell(0, 24).await {
        Err(SshError::InvalidInput) => {}
        other => panic!("expected InvalidInput, got {other:?}"),
    }
}

#[tokio::test]
#[ignore = "needs the OpenSSH fixture; run scripts/ssh-integration.sh"]
async fn an_unknown_subsystem_is_refused() {
    let fx = fixture();
    let store = trusted_store(&fx).await;
    let connection = SshConnection::connect(password_options(&fx, &fx.password), store)
        .await
        .expect("password login succeeds");
    match connection.open_subsystem("betterm-no-such-subsystem").await {
        Err(SshError::Protocol) => {}
        other => panic!("expected Protocol, got {other:?}"),
    }
}

#[tokio::test]
#[ignore = "needs the OpenSSH fixture; run scripts/ssh-integration.sh"]
async fn encrypted_key_login_succeeds_with_its_passphrase() {
    let fx = fixture();
    let store = trusted_store(&fx).await;
    let passphrase = key_passphrase();
    let connection = SshConnection::connect(
        key_options_at(&fx, &fx.encrypted_key_path, Some(passphrase)),
        store,
    )
    .await
    .expect("encrypted key login succeeds");
    let (shell, _events) = connection
        .open_shell(80, 24)
        .await
        .expect("the shell opens");
    shell.close().await.expect("close succeeds");
}

#[tokio::test]
#[ignore = "needs the OpenSSH fixture; run scripts/ssh-integration.sh"]
async fn encrypted_key_with_the_wrong_passphrase_is_invalid_key() {
    let fx = fixture();
    let store = trusted_store(&fx).await;
    let wrong = SecretString::new("not-the-fixture-passphrase".to_owned());
    let result = SshConnection::connect(
        key_options_at(&fx, &fx.encrypted_key_path, Some(wrong)),
        store,
    )
    .await;
    match result {
        Err(SshError::InvalidKey) => {}
        other => panic!("expected InvalidKey, got {other:?}"),
    }
}

#[tokio::test]
#[ignore = "needs the OpenSSH fixture; run scripts/ssh-integration.sh"]
async fn encrypted_key_without_a_passphrase_is_invalid_key() {
    let fx = fixture();
    let store = trusted_store(&fx).await;
    let result =
        SshConnection::connect(key_options_at(&fx, &fx.encrypted_key_path, None), store).await;
    match result {
        Err(SshError::InvalidKey) => {}
        other => panic!("expected InvalidKey, got {other:?}"),
    }
}

#[tokio::test]
#[ignore = "needs the OpenSSH fixture; run scripts/ssh-integration.sh"]
async fn a_key_the_server_does_not_list_is_auth_failed() {
    let fx = fixture();
    let store = trusted_store(&fx).await;
    let result =
        SshConnection::connect(key_options_at(&fx, &fx.unauthorized_key_path, None), store).await;
    match result {
        Err(SshError::AuthFailed) => {}
        other => panic!("expected AuthFailed, got {other:?}"),
    }
}

#[tokio::test]
#[ignore = "needs the OpenSSH fixture and its agent; run scripts/ssh-integration.sh"]
async fn agent_login_succeeds_with_a_key_loaded_in_the_agent() {
    let fx = fixture();
    let store = trusted_store(&fx).await;
    let options = ConnectOptions::new(HOST, fx.port, fx.user.clone(), Credentials::Agent);
    let connection = SshConnection::connect(options, store)
        .await
        .expect("agent login succeeds");
    let (shell, _events) = connection
        .open_shell(80, 24)
        .await
        .expect("the shell opens");
    shell.close().await.expect("close succeeds");
}

#[tokio::test]
#[ignore = "needs the OpenSSH fixture and its agent; run scripts/ssh-integration.sh"]
async fn a_refused_key_falls_through_to_the_agent() {
    let fx = fixture();
    let store = trusted_store(&fx).await;
    let options = key_options_at(&fx, &fx.unauthorized_key_path, None).then_try(Credentials::Agent);
    let _connection = SshConnection::connect(options, store)
        .await
        .expect("the agent method is accepted after the refused key");
}

#[tokio::test]
#[ignore = "needs the OpenSSH fixture and its agent; run scripts/ssh-integration.sh"]
async fn a_refused_password_falls_through_to_the_next_method() {
    let fx = fixture();
    let store = trusted_store(&fx).await;
    let options = password_options(&fx, "not-the-fixture-password").then_try(
        Credentials::Password(SecretString::new(fx.password.clone())),
    );
    let _connection = SshConnection::connect(options, store)
        .await
        .expect("the second password is accepted");
}

#[tokio::test]
#[ignore = "needs the OpenSSH fixture and its agent; run scripts/ssh-integration.sh"]
async fn refused_methods_in_turn_are_auth_failed() {
    let fx = fixture();
    let store = trusted_store(&fx).await;
    let options =
        password_options(&fx, "not-the-fixture-password").then_try(Credentials::Password(
            SecretString::new("also-not-the-fixture-password".to_owned()),
        ));
    match SshConnection::connect(options, store).await {
        Err(SshError::AuthFailed) => {}
        other => panic!("expected AuthFailed, got {other:?}"),
    }
}
