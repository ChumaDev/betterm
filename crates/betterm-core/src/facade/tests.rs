use std::path::{Path, PathBuf};

use super::connect::live_shell;
use super::*;
use crate::host::{self, HostInput};
use crate::host::{AuthKind, HostAuth};
use crate::session::{SessionEntry, SessionState};
use crate::ssh_import::tests::{Scratch, plain_key};
use crate::vault::VaultStatus;
use crate::vault::test_kdf;
use betterm_secret::{SecretBytes, SecretString};
use betterm_vault::{Host as VaultHost, HostAuth as VaultAuth, ItemId, Vault};

/// A port where nothing listens, so the connect is refused at once.
const CLOSED_PORT: u16 = 1;
const PASSWORD: &str = "facade-test-password";
const NEW_PASSWORD: &str = "facade-new-password";

/// Compile-time check that a future is `Send`.
fn assert_send<T: Send>(_future: &T) {}

/// The text of a temporary path. The tests only build UTF-8 paths.
fn as_text(path: &Path) -> &str {
    path.to_str().expect("a temporary path is UTF-8")
}

fn password(text: &str) -> SecretString {
    SecretString::new(text.to_owned())
}

/// The vault file of a scratch folder.
fn vault_path(scratch: &Scratch) -> PathBuf {
    scratch.path().join("vault.betterm")
}

/// A Betterm with a new vault in `scratch`, created and open.
fn unlocked(scratch: &Scratch) -> Betterm {
    let betterm = Betterm::with_test_vault(vault_path(scratch), test_kdf());
    betterm
        .create_vault(password(PASSWORD))
        .expect("the vault is created");
    betterm
}

fn input_for(port: u16) -> HostInput {
    HostInput {
        name: "unit".to_owned(),
        group: None,
        hostname: "127.0.0.1".to_owned(),
        port,
        username: "unit-user".to_owned(),
        tags: vec![],
        auth: Some(HostAuth::Password(SecretString::new(
            "unit-password".to_owned(),
        ))),
    }
}

/// A key login to `port` on the loopback address. The key bytes are not a real key, and nothing here parses them.
fn key_input_for(port: u16) -> HostInput {
    HostInput {
        name: "key-unit".to_owned(),
        group: None,
        hostname: "127.0.0.1".to_owned(),
        port,
        username: "unit-user".to_owned(),
        tags: vec![],
        auth: Some(HostAuth::Key {
            key_pem: SecretBytes::new(b"not-a-real-key-test-only".to_vec()),
            passphrase: None,
        }),
    }
}

/// The vault file of `scratch`, opened past the facade, to read the records that the facade wrote.
fn raw_vault(scratch: &Scratch) -> Vault {
    Vault::open(&vault_path(scratch), password(PASSWORD)).expect("the vault file opens")
}

/// The key record that the stored host `host_id` refers to.
fn key_id_of(scratch: &Scratch, host_id: &str) -> ItemId {
    let stored = raw_vault(scratch)
        .hosts()
        .expect("the hosts decrypt")
        .into_iter()
        .find(|host| Uuid::from_bytes(host.id.0).to_string() == host_id)
        .expect("the host is stored");
    match stored.auth {
        VaultAuth::Key(key) => key,
        _ => panic!("the host is a key login"),
    }
}

#[test]
fn a_host_round_trips_through_the_api() {
    let scratch = Scratch::new("facade-round");
    let betterm = unlocked(&scratch);
    let view = betterm.add_host(input_for(22)).expect("valid input");
    assert_eq!(betterm.list_hosts(), vec![view.clone()]);
    betterm.remove_host(&view.id).expect("the host exists");
    assert!(betterm.list_hosts().is_empty());
}

#[test]
fn add_host_with_a_null_secret_is_invalid_input() {
    let scratch = Scratch::new("facade-null");
    let betterm = unlocked(&scratch);
    let mut input = input_for(22);
    input.auth = None;
    let error = betterm.add_host(input).expect_err("add needs a secret");
    assert_eq!(error.code(), ErrorCode::InvalidInput);
    assert_eq!(error.detail(), None);
    assert!(betterm.list_hosts().is_empty());
}

#[test]
fn update_host_replaces_the_fields_and_keeps_the_stored_secret() {
    let scratch = Scratch::new("facade-update");
    let betterm = unlocked(&scratch);
    let view = betterm.add_host(input_for(22)).expect("valid input");
    let mut input = input_for(2022);
    input.name = "renamed".to_owned();
    input.auth = None;
    let updated = betterm
        .update_host(&view.id, input)
        .expect("the host exists");
    assert_eq!(updated.id, view.id);
    assert_eq!(updated.name, "renamed");
    assert_eq!(updated.port, 2022);
    assert_eq!(betterm.list_hosts(), vec![updated]);
}

#[test]
fn update_host_with_an_unknown_or_malformed_id_is_not_found() {
    let scratch = Scratch::new("facade-update-missing");
    let betterm = unlocked(&scratch);
    for id in ["not-a-uuid", &Uuid::nil().to_string()] {
        let error = betterm
            .update_host(id, input_for(22))
            .expect_err("nothing has that id");
        assert_eq!(error.code(), ErrorCode::NotFound);
        assert_eq!(error.detail(), None);
    }
}

#[test]
fn removing_an_unknown_or_malformed_id_is_not_found() {
    let scratch = Scratch::new("facade-remove-missing");
    let betterm = unlocked(&scratch);
    for id in ["not-a-uuid", &Uuid::nil().to_string()] {
        let error = betterm.remove_host(id).expect_err("nothing has that id");
        assert_eq!(error.code(), ErrorCode::NotFound);
    }
}

#[test]
fn the_event_receiver_can_be_taken_once() {
    let betterm = Betterm::new();
    assert!(betterm.event_receiver().is_some());
    assert!(betterm.event_receiver().is_none());
}

#[test]
fn debug_output_names_no_host() {
    let scratch = Scratch::new("facade-debug");
    let betterm = unlocked(&scratch);
    betterm.add_host(input_for(22)).expect("valid input");
    let rendered = format!("{betterm:?}");
    assert!(!rendered.contains("127.0.0.1"));
    assert!(!rendered.contains("unit-password"));
    assert!(!rendered.contains("vault.betterm"));
}

#[test]
fn without_a_vault_path_every_vault_command_is_absent() {
    let betterm = Betterm::new();
    assert_eq!(betterm.vault_status(), VaultStatus::Absent);
    assert!(betterm.list_hosts().is_empty());
    let add = betterm.add_host(input_for(22)).expect_err("no vault");
    assert_eq!(add.code(), ErrorCode::VaultAbsent);
    assert_eq!(add.detail(), None);
    let unlock = betterm
        .unlock_vault(password(PASSWORD))
        .expect_err("no vault to open");
    assert_eq!(unlock.code(), ErrorCode::VaultAbsent);
    let restore = betterm
        .restore_vault(password("a code"), password(PASSWORD))
        .expect_err("no vault to restore");
    assert_eq!(restore.code(), ErrorCode::VaultAbsent);
    let create = betterm
        .create_vault(password(PASSWORD))
        .expect_err("there is nowhere to write");
    assert_eq!(create.code(), ErrorCode::VaultIo);
}

#[test]
fn a_configured_path_with_no_file_is_absent_and_unlock_reports_it() {
    let scratch = Scratch::new("facade-no-file");
    let betterm = Betterm::with_test_vault(vault_path(&scratch), test_kdf());
    assert_eq!(betterm.vault_status(), VaultStatus::Absent);
    let unlock = betterm
        .unlock_vault(password(PASSWORD))
        .expect_err("there is no file to open");
    assert_eq!(unlock.code(), ErrorCode::VaultAbsent);
    let add = betterm
        .add_host(input_for(22))
        .expect_err("there is no vault");
    assert_eq!(add.code(), ErrorCode::VaultAbsent);
    assert_eq!(betterm.vault_status(), VaultStatus::Absent);
}

#[test]
fn create_vault_returns_a_code_once_and_leaves_the_vault_open() {
    let scratch = Scratch::new("facade-create");
    let betterm = Betterm::with_test_vault(vault_path(&scratch), test_kdf());
    assert_eq!(betterm.vault_status(), VaultStatus::Absent);
    let code = betterm
        .create_vault(password(PASSWORD))
        .expect("the vault is created");
    assert!(!code.expose_secret().is_empty());
    assert_eq!(betterm.vault_status(), VaultStatus::Unlocked);

    let again = betterm
        .create_vault(password(PASSWORD))
        .expect_err("a vault exists");
    assert_eq!(again.code(), ErrorCode::VaultExists);
    assert_eq!(again.detail(), None);
}

#[tokio::test]
async fn locking_makes_every_host_command_report_vault_locked() {
    let scratch = Scratch::new("facade-locked");
    let betterm = unlocked(&scratch);
    let view = betterm.add_host(input_for(22)).expect("valid input");
    betterm.lock_vault();
    assert_eq!(betterm.vault_status(), VaultStatus::Locked);
    assert!(betterm.list_hosts().is_empty());

    let id = view.id.clone();
    let locked_code = |error: CoreError| {
        assert_eq!(error.detail(), None);
        error.code()
    };
    assert_eq!(
        locked_code(betterm.add_host(input_for(22)).expect_err("locked")),
        ErrorCode::VaultLocked
    );
    assert_eq!(
        locked_code(betterm.update_host(&id, input_for(22)).expect_err("locked")),
        ErrorCode::VaultLocked
    );
    assert_eq!(
        locked_code(betterm.remove_host(&id).expect_err("locked")),
        ErrorCode::VaultLocked
    );
    // The vault gate comes before the file is read, so a path that does not exist still reports the lock.
    assert_eq!(
        locked_code(
            betterm
                .import_ssh_config(Some("/no/such/betterm/config"))
                .expect_err("locked")
        ),
        ErrorCode::VaultLocked
    );
    assert_eq!(
        locked_code(
            betterm
                .connect(&id, false, 80, 24)
                .await
                .expect_err("locked")
        ),
        ErrorCode::VaultLocked
    );
    assert_eq!(
        locked_code(betterm.sftp_open(&id, false).await.expect_err("locked")),
        ErrorCode::VaultLocked
    );

    betterm
        .unlock_vault(password(PASSWORD))
        .expect("the password unlocks");
    assert_eq!(betterm.list_hosts(), vec![view]);
}

#[test]
fn unlocking_with_the_wrong_password_is_wrong_password_and_stays_locked() {
    let scratch = Scratch::new("facade-wrong");
    let betterm = unlocked(&scratch);
    betterm.lock_vault();
    let error = betterm
        .unlock_vault(password("not-the-password"))
        .expect_err("the password is wrong");
    assert_eq!(error.code(), ErrorCode::WrongPassword);
    assert_eq!(error.detail(), None);
    assert_eq!(betterm.vault_status(), VaultStatus::Locked);
    betterm
        .unlock_vault(password(PASSWORD))
        .expect("the right password unlocks");
    assert_eq!(betterm.vault_status(), VaultStatus::Unlocked);
}

#[test]
fn hosts_persist_through_a_new_instance_on_the_same_file() {
    let scratch = Scratch::new("facade-persist");
    let added = {
        let betterm = unlocked(&scratch);
        betterm.add_host(input_for(22)).expect("valid input")
    };

    let second = Betterm::with_test_vault(vault_path(&scratch), test_kdf());
    assert_eq!(second.vault_status(), VaultStatus::Locked);
    assert!(second.list_hosts().is_empty());
    second
        .unlock_vault(password(PASSWORD))
        .expect("the password unlocks");
    assert_eq!(second.list_hosts(), vec![added.clone()]);

    let mut renamed = input_for(2022);
    renamed.name = "renamed".to_owned();
    renamed.auth = None;
    let updated = second
        .update_host(&added.id, renamed)
        .expect("the host exists");
    drop(second);

    let third = Betterm::with_test_vault(vault_path(&scratch), test_kdf());
    third
        .unlock_vault(password(PASSWORD))
        .expect("the password unlocks");
    assert_eq!(third.list_hosts(), vec![updated]);
    third.remove_host(&added.id).expect("the host exists");
    drop(third);

    let fourth = Betterm::with_test_vault(vault_path(&scratch), test_kdf());
    fourth
        .unlock_vault(password(PASSWORD))
        .expect("the password unlocks");
    assert!(fourth.list_hosts().is_empty());
}

#[test]
fn restore_with_the_recovery_code_sets_a_new_password() {
    let scratch = Scratch::new("facade-restore");
    let code = {
        let betterm = Betterm::with_test_vault(vault_path(&scratch), test_kdf());
        let code = betterm
            .create_vault(password(PASSWORD))
            .expect("the vault is created")
            .expose_secret()
            .to_owned();
        betterm.add_host(input_for(22)).expect("valid input");
        betterm.lock_vault();
        code
    };

    let betterm = Betterm::with_test_vault(vault_path(&scratch), test_kdf());
    betterm
        .restore_vault(password(&code), password(NEW_PASSWORD))
        .expect("the code opens the vault");
    assert_eq!(betterm.vault_status(), VaultStatus::Unlocked);
    assert_eq!(betterm.list_hosts().len(), 1);

    betterm.lock_vault();
    let old = betterm
        .unlock_vault(password(PASSWORD))
        .expect_err("the old password no longer works");
    assert_eq!(old.code(), ErrorCode::WrongPassword);
    betterm
        .unlock_vault(password(NEW_PASSWORD))
        .expect("the new password opens the vault");
    assert_eq!(betterm.list_hosts().len(), 1);
}

#[test]
fn restore_with_a_malformed_or_foreign_code_is_recovery_invalid() {
    let scratch = Scratch::new("facade-recovery");
    let betterm = unlocked(&scratch);
    betterm.lock_vault();

    let malformed = betterm
        .restore_vault(password("not a recovery code"), password(NEW_PASSWORD))
        .expect_err("a malformed code is refused");
    assert_eq!(malformed.code(), ErrorCode::RecoveryInvalid);
    assert_eq!(malformed.detail(), None);
    assert_eq!(betterm.vault_status(), VaultStatus::Locked);

    let other_scratch = Scratch::new("facade-foreign");
    let other = Betterm::with_test_vault(vault_path(&other_scratch), test_kdf());
    let foreign = other
        .create_vault(password(PASSWORD))
        .expect("the other vault is created")
        .expose_secret()
        .to_owned();
    let not_this_vault = betterm
        .restore_vault(password(&foreign), password(NEW_PASSWORD))
        .expect_err("a code of another vault is refused");
    assert_eq!(not_this_vault.code(), ErrorCode::RecoveryInvalid);
    assert_eq!(betterm.vault_status(), VaultStatus::Locked);
}

#[test]
fn a_tampered_vault_file_fails_the_unlock_with_vault_integrity() {
    let scratch = Scratch::new("facade-tamper");
    {
        let betterm = unlocked(&scratch);
        betterm.add_host(input_for(22)).expect("valid input");
    }
    let path = vault_path(&scratch);
    let mut bytes = std::fs::read(&path).expect("the vault file is read");
    let last = bytes.len() - 1;
    bytes[last] ^= 0x01;
    std::fs::write(&path, &bytes).expect("the vault file is written");

    let betterm = Betterm::with_test_vault(path, test_kdf());
    let error = betterm
        .unlock_vault(password(PASSWORD))
        .expect_err("the file was changed");
    assert_eq!(error.code(), ErrorCode::VaultIntegrity);
    assert_eq!(error.detail(), None);
    assert_eq!(betterm.vault_status(), VaultStatus::Locked);
}

#[test]
fn a_key_login_and_a_group_name_are_stored_and_listed() {
    let scratch = Scratch::new("facade-key-group");
    let betterm = unlocked(&scratch);
    let mut keyed = key_input_for(CLOSED_PORT);
    keyed.group = Some("lab".to_owned());
    let view = betterm
        .add_host(keyed)
        .expect("a key login and a group are stored");
    assert_eq!(view.auth_kind, AuthKind::Key);
    assert_eq!(view.group.as_deref(), Some("lab"));
    assert_eq!(betterm.list_hosts(), vec![view]);
    assert!(!format!("{:?}", betterm.list_hosts()).contains("not-a-real-key"));
}

#[test]
fn hosts_share_one_group_record_for_one_exact_name() {
    let scratch = Scratch::new("facade-groups");
    let betterm = unlocked(&scratch);
    let mut first = input_for(22);
    first.group = Some("lab".to_owned());
    let mut second = input_for(2022);
    second.name = "second".to_owned();
    second.group = Some("lab".to_owned());
    let mut other_case = input_for(2222);
    other_case.name = "third".to_owned();
    other_case.group = Some("Lab".to_owned());
    betterm.add_host(first).expect("stored");
    betterm.add_host(second).expect("stored");
    betterm.add_host(other_case).expect("stored");

    let mut names: Vec<String> = raw_vault(&scratch)
        .groups()
        .expect("the groups decrypt")
        .into_iter()
        .map(|group| group.name)
        .collect();
    names.sort();
    assert_eq!(
        names,
        vec!["Lab".to_owned(), "lab".to_owned()],
        "one group record per exact name"
    );
    let in_lab = betterm
        .list_hosts()
        .iter()
        .filter(|view| view.group.as_deref() == Some("lab"))
        .count();
    assert_eq!(in_lab, 2);
}

#[test]
fn a_refused_key_or_group_input_writes_nothing() {
    let scratch = Scratch::new("facade-refused-writes");
    let betterm = unlocked(&scratch);
    let before = std::fs::read(vault_path(&scratch)).expect("the vault file is read");

    let mut blank_group = key_input_for(22);
    blank_group.group = Some("   ".to_owned());
    let error = betterm
        .add_host(blank_group)
        .expect_err("a blank group is refused");
    assert_eq!(error.code(), ErrorCode::InvalidInput);

    let mut no_secret = input_for(22);
    no_secret.group = Some("lab".to_owned());
    no_secret.auth = None;
    let error = betterm
        .add_host(no_secret)
        .expect_err("an add needs a secret");
    assert_eq!(error.code(), ErrorCode::InvalidInput);

    assert_eq!(
        std::fs::read(vault_path(&scratch)).expect("the vault file is read"),
        before,
        "nothing was written"
    );
    assert!(betterm.list_hosts().is_empty());
}

#[test]
fn a_key_update_replaces_the_key_record_and_removes_the_old_one() {
    let scratch = Scratch::new("facade-key-update");
    let betterm = unlocked(&scratch);
    let view = betterm
        .add_host(key_input_for(CLOSED_PORT))
        .expect("stored");
    let old_key = key_id_of(&scratch, &view.id);
    let updated = betterm
        .update_host(&view.id, key_input_for(CLOSED_PORT))
        .expect("updated");
    let new_key = key_id_of(&scratch, &updated.id);
    assert_ne!(old_key, new_key, "a key update stores a new key record");
    let vault = raw_vault(&scratch);
    assert!(
        vault.get_ssh_key(old_key).expect("get").is_none(),
        "the old key record is removed"
    );
    assert!(vault.get_ssh_key(new_key).expect("get").is_some());
}

#[test]
fn an_update_without_a_secret_keeps_the_key_record() {
    let scratch = Scratch::new("facade-key-keep");
    let betterm = unlocked(&scratch);
    let view = betterm
        .add_host(key_input_for(CLOSED_PORT))
        .expect("stored");
    let key = key_id_of(&scratch, &view.id);
    let mut renamed = key_input_for(2022);
    renamed.auth = None;
    betterm
        .update_host(&view.id, renamed)
        .expect("the key is kept");
    assert_eq!(key_id_of(&scratch, &view.id), key);
    assert!(raw_vault(&scratch).get_ssh_key(key).expect("get").is_some());
}

#[test]
fn removing_a_key_host_removes_its_key_record() {
    let scratch = Scratch::new("facade-key-remove");
    let betterm = unlocked(&scratch);
    let view = betterm
        .add_host(key_input_for(CLOSED_PORT))
        .expect("stored");
    let key = key_id_of(&scratch, &view.id);
    betterm.remove_host(&view.id).expect("the host exists");
    assert!(raw_vault(&scratch).get_ssh_key(key).expect("get").is_none());
}

#[tokio::test]
async fn a_key_login_loads_its_key_record_before_it_connects() {
    let scratch = Scratch::new("facade-key-connect");
    let betterm = unlocked(&scratch);
    let view = betterm
        .add_host(key_input_for(CLOSED_PORT))
        .expect("stored");
    // Nothing listens on the port, so the login reaches the network and fails there, which shows the key record
    // was loaded.
    let error = betterm
        .connect(&view.id, false, 80, 24)
        .await
        .expect_err("nothing listens on the port");
    assert_eq!(error.code(), ErrorCode::Unreachable);
    let sftp = betterm
        .sftp_open(&view.id, false)
        .await
        .expect_err("nothing listens on the port");
    assert_eq!(sftp.code(), ErrorCode::Unreachable);
}

#[tokio::test]
async fn a_key_host_whose_key_record_is_missing_is_not_found() {
    let scratch = Scratch::new("facade-key-missing");
    let betterm = unlocked(&scratch);
    drop(betterm);
    let host_id = host::item_id(Uuid::now_v7());
    let mut raw = raw_vault(&scratch);
    raw.put_host(VaultHost {
        id: host_id,
        name: "orphan".to_owned(),
        group: None,
        hostname: "127.0.0.1".to_owned(),
        port: CLOSED_PORT,
        username: Some("unit-user".to_owned()),
        tags: vec![],
        auth: VaultAuth::Key(ItemId([0x77; 16])),
    })
    .expect("the host record is stored");
    drop(raw);

    let betterm = Betterm::with_test_vault(vault_path(&scratch), test_kdf());
    betterm
        .unlock_vault(password(PASSWORD))
        .expect("the password unlocks");
    let id = Uuid::from_bytes(host_id.0).to_string();
    let error = betterm
        .connect(&id, false, 80, 24)
        .await
        .expect_err("the key record is missing");
    assert_eq!(error.code(), ErrorCode::NotFound);
    assert_eq!(error.detail(), None);
    let sftp = betterm
        .sftp_open(&id, false)
        .await
        .expect_err("the key record is missing");
    assert_eq!(sftp.code(), ErrorCode::NotFound);
    assert_eq!(
        betterm.list_hosts().first().map(|view| view.auth_kind),
        Some(AuthKind::Key)
    );
}

#[test]
fn key_and_group_commands_while_locked_are_vault_locked() {
    let scratch = Scratch::new("facade-locked-keys");
    let betterm = unlocked(&scratch);
    let view = betterm.add_host(input_for(22)).expect("valid input");
    betterm.lock_vault();
    let mut grouped = input_for(22);
    grouped.group = Some("lab".to_owned());
    let code = |error: CoreError| {
        assert_eq!(error.detail(), None);
        error.code()
    };
    assert_eq!(
        code(betterm.add_host(key_input_for(22)).expect_err("locked")),
        ErrorCode::VaultLocked
    );
    assert_eq!(
        code(betterm.add_host(grouped).expect_err("locked")),
        ErrorCode::VaultLocked
    );
    assert_eq!(
        code(
            betterm
                .update_host(&view.id, key_input_for(22))
                .expect_err("locked")
        ),
        ErrorCode::VaultLocked
    );
}

#[tokio::test]
async fn connect_to_an_unknown_host_is_not_found() {
    let scratch = Scratch::new("facade-connect-missing");
    let betterm = unlocked(&scratch);
    let error = betterm
        .connect(&Uuid::nil().to_string(), false, 80, 24)
        .await
        .expect_err("no such host");
    assert_eq!(error.code(), ErrorCode::NotFound);
}

#[tokio::test]
async fn connect_refuses_a_zero_size_before_it_connects() {
    let scratch = Scratch::new("facade-zero");
    let betterm = unlocked(&scratch);
    let view = betterm
        .add_host(input_for(CLOSED_PORT))
        .expect("valid input");
    let error = betterm
        .connect(&view.id, false, 0, 24)
        .await
        .expect_err("zero columns");
    assert_eq!(error.code(), ErrorCode::InvalidInput);
}

#[tokio::test]
async fn a_refused_connect_is_unreachable_and_reports_an_error_state() {
    let scratch = Scratch::new("facade-refused");
    let betterm = unlocked(&scratch);
    let mut events = betterm.event_receiver().expect("the receiver is free");
    let view = betterm
        .add_host(input_for(CLOSED_PORT))
        .expect("valid input");

    let error = betterm
        .connect(&view.id, false, 80, 24)
        .await
        .expect_err("nothing listens on the port");
    assert_eq!(error.code(), ErrorCode::Unreachable);
    assert_eq!(error.detail(), None);

    let first = events.recv().await.expect("connecting is sent");
    assert!(matches!(
        first,
        SessionEventView::State {
            state: SessionState::Connecting,
            code: None,
            ..
        }
    ));
    let second = events.recv().await.expect("the failure is sent");
    assert!(matches!(
        second,
        SessionEventView::State {
            state: SessionState::Error,
            code: Some(ErrorCode::Unreachable),
            ..
        }
    ));
}

#[tokio::test]
async fn an_agent_login_is_routed_and_a_closed_port_is_unreachable() {
    let scratch = Scratch::new("facade-agent");
    let betterm = unlocked(&scratch);
    let view = betterm
        .add_host(input_for(CLOSED_PORT))
        .expect("valid input");
    // The UI cannot create an agent login yet, so the stored record is changed in the vault file. The core is
    // locked meanwhile, so its in-memory copy cannot overwrite the change.
    betterm.lock_vault();
    let mut vault = raw_vault(&scratch);
    let id = ItemId(Uuid::parse_str(&view.id).expect("a host id").into_bytes());
    let mut record = vault.get_host(id).expect("the host is stored");
    record.auth = VaultAuth::Agent;
    vault.put_host(record).expect("the agent login is stored");
    drop(vault);
    betterm
        .unlock_vault(password(PASSWORD))
        .expect("the vault unlocks again");

    let error = betterm
        .connect(&view.id, false, 80, 24)
        .await
        .expect_err("nothing listens on the port");
    assert_eq!(error.code(), ErrorCode::Unreachable);
}

#[tokio::test]
async fn session_calls_on_an_unknown_session_are_not_found() {
    let betterm = Betterm::new();
    let unknown = Uuid::nil().to_string();
    let write = betterm
        .session_write(&unknown, "aGk=")
        .await
        .expect_err("no session");
    assert_eq!(write.code(), ErrorCode::NotFound);
    let resize = betterm
        .session_resize(&unknown, 80, 24)
        .await
        .expect_err("no session");
    assert_eq!(resize.code(), ErrorCode::NotFound);
    let close = betterm
        .session_close(&unknown)
        .await
        .expect_err("no session");
    assert_eq!(close.code(), ErrorCode::NotFound);
    let malformed = betterm
        .session_write("not-a-uuid", "")
        .await
        .expect_err("malformed");
    assert_eq!(malformed.code(), ErrorCode::NotFound);
}

#[tokio::test]
async fn sftp_calls_on_an_unknown_session_are_sftp_closed() {
    let betterm = Betterm::new();
    for id in ["not-a-uuid", &Uuid::nil().to_string()] {
        let home = betterm.sftp_home(id).await.expect_err("no session");
        assert_eq!(home.code(), ErrorCode::SftpClosed);
        let list = betterm.sftp_list(id, "/").await.expect_err("no session");
        assert_eq!(list.code(), ErrorCode::SftpClosed);
        let close = betterm.sftp_close(id).await.expect_err("no session");
        assert_eq!(close.code(), ErrorCode::SftpClosed);
        assert_eq!(close.detail(), None);
    }
}

#[tokio::test]
async fn sftp_open_for_an_unknown_host_is_not_found_and_opens_nothing() {
    let scratch = Scratch::new("facade-sftp-missing");
    let betterm = unlocked(&scratch);
    let error = betterm
        .sftp_open(&Uuid::nil().to_string(), false)
        .await
        .expect_err("no such host");
    assert_eq!(error.code(), ErrorCode::NotFound);
    assert_eq!(error.detail(), None);
}

#[tokio::test]
async fn sftp_open_to_a_refused_port_is_unreachable() {
    let scratch = Scratch::new("facade-sftp-refused");
    let betterm = unlocked(&scratch);
    let view = betterm
        .add_host(input_for(CLOSED_PORT))
        .expect("valid input");
    let error = betterm
        .sftp_open(&view.id, false)
        .await
        .expect_err("nothing listens on the port");
    assert_eq!(error.code(), ErrorCode::Unreachable);
    assert_eq!(error.detail(), None);
}

#[test]
fn the_api_is_shareable_across_threads() {
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<Betterm>();
}

#[test]
fn the_async_commands_produce_send_futures() {
    // The Tauri shell runs commands on its runtime, which needs `Send` futures. A std mutex guard held across
    // an await would make these futures `!Send`, so this test fails to compile.
    let betterm = Betterm::new();
    assert_send(&betterm.connect("id", false, 80, 24));
    assert_send(&betterm.session_write("id", "aGk="));
    assert_send(&betterm.session_resize("id", 80, 24));
    assert_send(&betterm.session_close("id"));
    assert_send(&betterm.sftp_open("id", false));
    assert_send(&betterm.sftp_home("id"));
    assert_send(&betterm.sftp_list("id", "/"));
    assert_send(&betterm.sftp_download("id", "/a", "/b"));
    assert_send(&betterm.sftp_upload("id", "/a", "/b"));
    assert_send(&betterm.sftp_mkdir("id", "/a"));
    assert_send(&betterm.sftp_remove("id", "/a", false));
    assert_send(&betterm.sftp_rename("id", "/a", "/b"));
    assert_send(&betterm.sftp_close("id"));
}

#[test]
fn a_session_entry_whose_shell_ended_is_session_closed() {
    let sessions: Sessions = Arc::new(Mutex::new(HashMap::new()));
    let session = Uuid::now_v7();
    locked(&sessions).insert(session, SessionEntry { shell: None });
    let error = live_shell(&sessions, session).expect_err("the shell ended");
    assert_eq!(error.code(), ErrorCode::SessionClosed);
}

#[test]
fn an_import_of_key_logins_stores_each_key_and_skips_it_the_next_time() {
    let scratch = Scratch::new("facade-import-keys");
    let key = scratch.write("keys/plain", &plain_key());
    let config = scratch.write(
        "config",
        &format!(
            "Host one\n  HostName one.example.test\n  User unit-user\n  IdentityFile {k}\n",
            k = key.display()
        ),
    );
    let betterm = unlocked(&scratch);
    let result = betterm
        .import_ssh_config(Some(as_text(&config)))
        .expect("a key login is stored");
    assert_eq!(result.imported.len(), 1);
    assert_eq!(result.imported[0].name, "one");
    assert_eq!(result.imported[0].auth_kind, AuthKind::Key);

    let again = betterm
        .import_ssh_config(Some(as_text(&config)))
        .expect("the second import runs");
    assert!(again.imported.is_empty(), "a stored alias is skipped");
    assert_eq!(betterm.list_hosts().len(), 1);
}

#[test]
fn an_import_whose_every_alias_is_skipped_adds_nothing_and_lists_them() {
    let scratch = Scratch::new("facade-import-skipped");
    let missing = scratch.path().join("keys/none");
    let config = scratch.write(
        "config",
        &format!(
            "Host locked\n  User unit-user\n  IdentityFile {missing}\n",
            missing = missing.display()
        ),
    );
    let betterm = unlocked(&scratch);
    let result = betterm
        .import_ssh_config(Some(as_text(&config)))
        .expect("nothing to add is not an error");
    assert!(result.imported.is_empty());
    assert_eq!(result.skipped.len(), 1);
    assert_eq!(result.skipped[0].reason.as_str(), "key-unreadable");
    assert!(betterm.list_hosts().is_empty());
}

#[test]
fn an_import_of_a_missing_file_is_not_found_and_of_a_bad_port_adds_nothing() {
    let scratch = Scratch::new("facade-bad");
    let betterm = unlocked(&scratch);
    let missing = scratch.path().join("absent");
    let error = betterm
        .import_ssh_config(Some(as_text(&missing)))
        .expect_err("no such file");
    assert_eq!(error.code(), ErrorCode::NotFound);

    let bad = scratch.write("bad", "Host a\n  Port 0\n");
    let error = betterm
        .import_ssh_config(Some(as_text(&bad)))
        .expect_err("a zero port is refused");
    assert_eq!(error.code(), ErrorCode::InvalidInput);
    assert!(betterm.list_hosts().is_empty());
}

#[test]
fn an_import_of_an_empty_path_is_invalid_input() {
    let scratch = Scratch::new("facade-empty");
    let error = unlocked(&scratch)
        .import_ssh_config(Some(""))
        .expect_err("an empty path is refused");
    assert_eq!(error.code(), ErrorCode::InvalidInput);
}

#[test]
fn the_view_kind_of_a_password_host_is_password() {
    let scratch = Scratch::new("facade-kind");
    let betterm = unlocked(&scratch);
    let view = betterm.add_host(input_for(22)).expect("valid input");
    assert_eq!(view.auth_kind, AuthKind::Password);
    assert_eq!(view.group, None);
}

#[test]
fn known_hosts_are_empty_and_refuse_their_actions_while_locked() {
    let scratch = Scratch::new("facade-known-locked");
    let betterm = unlocked(&scratch);
    assert_eq!(
        betterm
            .reset_known_host("not-an-id")
            .expect_err("a malformed id is refused")
            .code(),
        ErrorCode::NotFound
    );
    betterm.lock_vault();
    assert!(betterm.list_known_hosts().is_empty());
    let reset = betterm
        .reset_known_host(&Uuid::nil().to_string())
        .expect_err("the vault is locked");
    assert_eq!(reset.code(), ErrorCode::VaultLocked);
    let removed = betterm
        .remove_known_host(&Uuid::nil().to_string())
        .expect_err("the vault is locked");
    assert_eq!(removed.code(), ErrorCode::VaultLocked);
}
