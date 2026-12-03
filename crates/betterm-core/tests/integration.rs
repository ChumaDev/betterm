//! Integration test against the throwaway OpenSSH fixture.
//!
//! The test is ignored by default. `scripts/ssh-integration.sh` starts the fixture and sets the environment
//! variables it reads. The fixture user is throwaway, and its password appears only in that script.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use betterm_core::{Betterm, ErrorCode, HostAuth, HostInput, SessionEventView, SessionState};
use betterm_secret::SecretString;
use tokio::sync::mpsc;
use tokio::time::timeout;

/// No single wait in this test may exceed this.
const EVENT_TIMEOUT: Duration = Duration::from_secs(10);

/// A temporary folder for the vault file, removed when the test ends, even when it fails.
struct Scratch(std::path::PathBuf);

impl Scratch {
    fn new() -> Self {
        let path =
            std::env::temp_dir().join(format!("betterm-core-integration-{}", uuid::Uuid::now_v7()));
        std::fs::create_dir_all(&path).expect("a temporary folder");
        Self(path)
    }

    fn path(&self) -> &std::path::Path {
        &self.0
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
/// The message the test needs when the fixture is missing.
const SETUP_HINT: &str =
    "run scripts/ssh-integration.sh, which starts the fixture and sets these variables";

fn env_var(name: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| panic!("{name} is not set; {SETUP_HINT}"))
}

/// Reads the next event for `session` until `want` holds, and returns that event's state.
async fn wait_for_state(
    events: &mut mpsc::Receiver<SessionEventView>,
    session: &str,
    want: SessionState,
) {
    loop {
        let event = timeout(EVENT_TIMEOUT, events.recv())
            .await
            .expect("a state event arrives in time")
            .expect("the event channel stays open");
        if let SessionEventView::State {
            session_id, state, ..
        } = event
            && session_id == session
            && state == want
        {
            return;
        }
    }
}

/// Collects the decoded output of `session` until it contains `marker`, and returns everything collected.
async fn output_until(
    events: &mut mpsc::Receiver<SessionEventView>,
    session: &str,
    marker: &str,
) -> String {
    let mut collected = String::new();
    while !collected.contains(marker) {
        let event = timeout(EVENT_TIMEOUT, events.recv())
            .await
            .expect("output arrives in time")
            .expect("the event channel stays open");
        if let SessionEventView::Output {
            session_id,
            data_b64,
        } = event
            && session_id == session
        {
            let bytes = STANDARD.decode(data_b64).expect("output is base64");
            collected.push_str(&String::from_utf8_lossy(&bytes));
        }
    }
    collected
}

#[tokio::test]
#[ignore = "needs the OpenSSH fixture from scripts/ssh-integration.sh"]
async fn a_confirmed_host_key_opens_a_shell_that_streams_output() {
    let port: u16 = env_var("BETTERM_TEST_SSH_PORT")
        .parse()
        .expect("BETTERM_TEST_SSH_PORT is a port number");
    let user = env_var("BETTERM_TEST_USER");
    let password = env_var("BETTERM_TEST_PASSWORD");

    let scratch = Scratch::new();
    let betterm = Betterm::with_vault_path(scratch.path().join("vault.betterm"));
    betterm
        .create_vault(SecretString::new("integration-vault-password".to_owned()))
        .expect("the vault is created");
    let mut events = betterm
        .event_receiver()
        .expect("the event receiver is free");
    let host = betterm
        .add_host(HostInput {
            name: "fixture".to_owned(),
            group: None,
            hostname: "127.0.0.1".to_owned(),
            port,
            username: user,
            tags: Vec::new(),
            auth: Some(HostAuth::Password(SecretString::new(password))),
        })
        .expect("the fixture host is valid");

    // Without confirmation the unknown key stops the connect, and the detail is its fingerprint.
    let unknown = betterm
        .connect(&host.id, false, 80, 24)
        .await
        .expect_err("the server key is not trusted yet");
    assert_eq!(unknown.code(), ErrorCode::HostKeyUnknown);
    let fingerprint = unknown.detail().expect("the fingerprint is the detail");
    assert!(fingerprint.starts_with("SHA256:"), "unexpected detail");

    // Confirming the fingerprint stores the key and opens a shell.
    let session = betterm
        .connect(&host.id, true, 80, 24)
        .await
        .expect("the confirmed key connects");
    wait_for_state(&mut events, &session, SessionState::Connected).await;

    // The shell echoes what it runs. The marker appears in the output only once the shell evaluates the sum.
    let command = "echo bm-core-$((6*7))\n";
    betterm
        .session_write(&session, &STANDARD.encode(command))
        .await
        .expect("the shell accepts input");
    let output = output_until(&mut events, &session, "bm-core-42").await;
    assert!(output.contains("bm-core-42"));

    betterm
        .session_resize(&session, 100, 30)
        .await
        .expect("the PTY accepts a resize");
    betterm
        .session_close(&session)
        .await
        .expect("the shell closes");
    wait_for_state(&mut events, &session, SessionState::Closed).await;

    // After the UI closes a session, its id names nothing.
    let gone = betterm
        .session_write(&session, &STANDARD.encode("x"))
        .await
        .expect_err("the session was removed");
    assert_eq!(gone.code(), ErrorCode::NotFound);

    // The stored key now trusts the host without confirmation.
    let again = betterm
        .connect(&host.id, false, 80, 24)
        .await
        .expect("the stored key trusts the host");
    betterm
        .session_close(&again)
        .await
        .expect("the second shell closes");
}

#[tokio::test]
#[ignore = "needs the OpenSSH fixture and its ssh-agent from scripts/ssh-integration.sh"]
async fn an_agent_login_connects_with_the_key_the_agent_holds() {
    let port: u16 = env_var("BETTERM_TEST_SSH_PORT")
        .parse()
        .expect("BETTERM_TEST_SSH_PORT is a port number");
    let user = env_var("BETTERM_TEST_USER");
    let vault_password = "integration-vault-password";

    let scratch = Scratch::new();
    let vault_path = scratch.path().join("vault.betterm");
    let betterm = Betterm::with_vault_path(&vault_path);
    betterm
        .create_vault(SecretString::new(vault_password.to_owned()))
        .expect("the vault is created");
    let mut events = betterm
        .event_receiver()
        .expect("the event receiver is free");
    // The UI cannot create an agent login yet. The host is added with a password, and its record is then changed to
    // the agent login in the vault file, with the core locked so that its copy cannot overwrite the change.
    let host = betterm
        .add_host(HostInput {
            name: "agent fixture".to_owned(),
            group: None,
            hostname: "127.0.0.1".to_owned(),
            port,
            username: user,
            tags: Vec::new(),
            auth: Some(HostAuth::Password(SecretString::new(
                "unused-password".to_owned(),
            ))),
        })
        .expect("the fixture host is valid");
    betterm.lock_vault();
    {
        let mut vault =
            betterm_vault::Vault::open(&vault_path, SecretString::new(vault_password.to_owned()))
                .expect("the vault file opens");
        let id = betterm_vault::ItemId(
            uuid::Uuid::parse_str(&host.id)
                .expect("a host id")
                .into_bytes(),
        );
        let mut record = vault.get_host(id).expect("the host is stored");
        record.auth = betterm_vault::HostAuth::Agent;
        vault.put_host(record).expect("the agent login is stored");
    }
    betterm
        .unlock_vault(SecretString::new(vault_password.to_owned()))
        .expect("the vault unlocks again");

    // Without confirmation the unknown key stops the connect.
    let unknown = betterm
        .connect(&host.id, false, 80, 24)
        .await
        .expect_err("the server key is not trusted yet");
    assert_eq!(unknown.code(), ErrorCode::HostKeyUnknown);

    // Confirming the key lets the agent login authenticate with the key the fixture agent holds.
    let session = betterm
        .connect(&host.id, true, 80, 24)
        .await
        .expect("the agent login connects");
    wait_for_state(&mut events, &session, SessionState::Connected).await;
    betterm
        .session_close(&session)
        .await
        .expect("the shell closes");
    wait_for_state(&mut events, &session, SessionState::Closed).await;
}
