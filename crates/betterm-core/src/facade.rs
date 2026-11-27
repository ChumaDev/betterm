use core::fmt;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use betterm_crypto::constants::DESKTOP_KDF_DEFAULTS;
use betterm_secret::{SecretBytes, SecretString};
use betterm_sftp::{SftpClient, SftpError};
use betterm_ssh::{ConnectOptions, SshConnection, SshError};
use betterm_vault::{Group, Host as VaultHost, HostAuth as VaultAuth, ItemId, RecoveryCode, Vault};
use tokio::sync::mpsc;
use uuid::Uuid;

use crate::error::{CoreError, ErrorCode};
use crate::host::{self, HostInput, HostView};
use crate::known_hosts::ConnectVerifier;
use crate::session::{
    SessionEntry, SessionEventView, SessionState, Sessions, forward, locked, state_event,
};
use crate::sftp::{SftpEntryView, SftpSessions};
use crate::ssh_import::{self, Environment, ImportResult};
use crate::vault::{VaultSlot, VaultStatus};

/// Events buffered between the forwarders and the UI. When the buffer is full, the forwarders wait, and SSH flow
/// control slows the remote side.
const EVENT_BUFFER: usize = 256;

/// The API surface for the UI layer. The Tauri shell calls its methods, one per IPC command.
///
/// Ids are UUID strings. An id that names nothing, or is not a UUID, is `not-found`, except for an SFTP session id,
/// which is `sftp-closed`. Methods that open a session or write to one are `async`, so they need a Tokio runtime.
///
/// Hosts and known host keys live in the vault file at the path given to [`Betterm::with_vault_path`]. The vault
/// must be open for a host command or a connect to run, and while it is locked each of them returns `vault-locked`.
/// The open shells and the open SFTP sessions are held in memory.
pub struct Betterm {
    /// The vault file and the open vault. The host key verifiers share it.
    vault: Arc<VaultSlot>,
    /// The fingerprint from the last `host-key-unknown` error for each host. A `trust_host_key` connect or SFTP open
    /// uses it.
    pending_trust: Mutex<HashMap<Uuid, String>>,
    sessions: Sessions,
    sftp: SftpSessions<SftpClient>,
    events_tx: mpsc::Sender<SessionEventView>,
    events_rx: Mutex<Option<mpsc::Receiver<SessionEventView>>>,
}

impl fmt::Debug for Betterm {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Betterm").finish_non_exhaustive()
    }
}

impl Default for Betterm {
    fn default() -> Self {
        Self::new()
    }
}

impl Betterm {
    /// Creates a Betterm with no vault file configured. Every vault and host command then reports `vault-absent`,
    /// and `create_vault` reports `vault-io`, because there is nowhere to write. Use [`Betterm::with_vault_path`]
    /// to have a vault.
    #[must_use]
    pub fn new() -> Self {
        Self::with_slot(VaultSlot::new(None, DESKTOP_KDF_DEFAULTS))
    }

    /// Creates a Betterm whose vault is the file at `path`. Nothing is read until the vault is unlocked or created.
    /// The path is never logged, and no error or view carries it.
    #[must_use]
    pub fn with_vault_path(path: impl Into<PathBuf>) -> Self {
        Self::with_slot(VaultSlot::new(Some(path.into()), DESKTOP_KDF_DEFAULTS))
    }

    /// A Betterm with a vault at `path` that uses `kdf` for new vaults. The tests use the smallest valid costs.
    #[cfg(test)]
    fn with_test_vault(path: PathBuf, kdf: betterm_crypto::KdfParams) -> Self {
        Self::with_slot(VaultSlot::new(Some(path), kdf))
    }

    fn with_slot(vault: VaultSlot) -> Self {
        let (events_tx, events_rx) = mpsc::channel(EVENT_BUFFER);
        Self {
            vault: Arc::new(vault),
            pending_trust: Mutex::new(HashMap::new()),
            sessions: Arc::new(Mutex::new(HashMap::new())),
            sftp: SftpSessions::default(),
            events_tx,
            events_rx: Mutex::new(Some(events_rx)),
        }
    }

    /// Takes the session event receiver. It returns `Some` once, and the shell forwards events into it. The
    /// receiver must be drained: while it is full, output waits.
    #[must_use]
    pub fn event_receiver(&self) -> Option<mpsc::Receiver<SessionEventView>> {
        locked(&self.events_rx).take()
    }

    /// Whether the vault is absent, locked, or unlocked.
    #[must_use]
    pub fn vault_status(&self) -> VaultStatus {
        self.vault.status()
    }

    /// Creates the vault at the configured path with `password`, and opens it. It returns the recovery code, which
    /// the caller shows once. The core keeps no copy of it.
    ///
    /// # Errors
    ///
    /// Returns `vault-exists` when a file is at the path, and `vault-io` when the file cannot be written or no path
    /// is configured. Nothing changes on error.
    pub fn create_vault(&self, password: SecretString) -> Result<RecoveryCode, CoreError> {
        self.vault.create(password)
    }

    /// Opens the vault with `password`. An open vault stays open, and its password is not checked again.
    ///
    /// # Errors
    ///
    /// Returns `wrong-password` when the password does not open the vault, `vault-absent` when there is no vault,
    /// `vault-integrity` when the file fails its check, and `vault-io` when it cannot be read.
    pub fn unlock_vault(&self, password: SecretString) -> Result<(), CoreError> {
        self.vault.unlock(password)
    }

    /// Closes the vault and drops its key, which zeroizes. The open shells and SFTP sessions stay open.
    pub fn lock_vault(&self) {
        self.vault.lock();
    }

    /// Opens the vault with its recovery code and sets a new password. The records do not change, and the old
    /// password stops working.
    ///
    /// # Errors
    ///
    /// Returns `recovery-invalid` when the code is malformed or does not open this vault, and `vault-absent` when
    /// there is no vault. On error the vault keeps its state.
    pub fn restore_vault(
        &self,
        recovery_code: SecretString,
        new_password: SecretString,
    ) -> Result<(), CoreError> {
        self.vault.restore(recovery_code, new_password)
    }

    /// Lists the hosts in id order, each with the name of its group. The list is empty while the vault is locked or
    /// absent. Its signature has no error, so a read that fails after the vault opened also gives an empty list.
    #[must_use]
    pub fn list_hosts(&self) -> Vec<HostView> {
        self.vault
            .with_open(|vault| {
                let groups = host::group_names(vault.groups()?);
                Ok(host::host_views(vault.hosts()?, &groups))
            })
            .unwrap_or_default()
    }

    /// Stores a host and returns its view. A key login is stored in its own key record, and a group name is found
    /// among the stored groups or creates one.
    ///
    /// # Errors
    ///
    /// Returns `vault-locked` or `vault-absent` when the vault is not open, `invalid-input` when a field cannot
    /// connect, such as an empty host name, a blank group name, or a port of zero, and when `auth` is `None`. A
    /// refused input stores nothing.
    pub fn add_host(&self, input: HostInput) -> Result<HostView, CoreError> {
        self.vault
            .with_open(|vault| write_host(vault, Uuid::now_v7(), input, None))
    }

    /// Replaces the fields of a stored host and returns its view. An `auth` of `None` keeps the stored secret. A
    /// new key login replaces the old key record, which is removed when no host refers to it any more. Connections
    /// that are open keep the host they were made with.
    ///
    /// # Errors
    ///
    /// Returns `vault-locked` or `vault-absent` when the vault is not open, `not-found` for an unknown host, and
    /// `invalid-input` for a field that cannot connect, or for a blank group name.
    pub fn update_host(&self, host_id: &str, input: HostInput) -> Result<HostView, CoreError> {
        let (host, view) = self.vault.with_open(|vault| {
            let host = parse_id(host_id)?;
            let stored = vault.get_host(host::item_id(host))?;
            let previous_key = key_of(&stored.auth);
            let view = write_host(vault, host, input, Some(stored.auth))?;
            release_key(vault, previous_key);
            Ok((host, view))
        })?;
        // The fingerprint of an earlier attempt named the old target, so it no longer applies.
        locked(&self.pending_trust).remove(&host);
        Ok(view)
    }

    /// Removes a host from the vault, and the key record of its key login when no other host refers to that key.
    /// Its known-host key stays, and so do its open sessions.
    ///
    /// # Errors
    ///
    /// Returns `vault-locked` or `vault-absent` when the vault is not open, and `not-found` when no host has that id.
    pub fn remove_host(&self, host_id: &str) -> Result<(), CoreError> {
        let host = self.vault.with_open(|vault| {
            let host = parse_id(host_id)?;
            let key = key_of(&vault.get_host(host::item_id(host))?.auth);
            vault.remove_host(host::item_id(host))?;
            release_key(vault, key);
            Ok(host)
        })?;
        locked(&self.pending_trust).remove(&host);
        Ok(())
    }

    /// Imports the hosts of an OpenSSH config file. `path` names the file, and `None` names `.ssh/config` in the
    /// home directory of the local user. Each concrete `Host` alias becomes a host, with its key read from the
    /// identity file it names. An alias that is already stored under the same name and host name is left out. Every
    /// other alias that is not imported is listed in `skipped` with its reason.
    ///
    /// Key files are read here, and the bytes stay in secret types. No key is parsed or decrypted. Each imported key
    /// is stored in its own key record, as a key login is.
    ///
    /// # Errors
    ///
    /// Returns `vault-locked` or `vault-absent` when the vault is not open. Returns `not-found` when the file or the
    /// home directory is missing, `permission-denied` when the file cannot be read, and `invalid-input` for a path
    /// that is empty, a file that is too large, or a config with a bad `Port`. Nothing is added when the import
    /// fails before its writes.
    pub fn import_ssh_config(&self, path: Option<&str>) -> Result<ImportResult, CoreError> {
        let existing = self.stored_names()?;
        let home = ssh_import::home_dir();
        let local_user = ssh_import::local_user_name();
        let config = ssh_import::config_path(path, home.as_deref())?;
        let text = ssh_import::read_config(&config)?;
        let env = Environment {
            home: home.as_deref(),
            local_user: local_user.as_deref(),
        };
        self.import_text(&text, &env, &existing)
    }

    /// The name and host name of every stored host. The import uses them to skip a host it has already stored.
    fn stored_names(&self) -> Result<Vec<(String, String)>, CoreError> {
        self.vault.with_open(|vault| Ok(names_of(&vault.hosts()?)))
    }

    /// Plans the import of a config text and adds its hosts. The plan reads the keys first, and every candidate is
    /// checked before any write, so an import that fails on a bad `Port` or a blank field adds nothing.
    fn import_text(
        &self,
        text: &str,
        env: &Environment<'_>,
        existing: &[(String, String)],
    ) -> Result<ImportResult, CoreError> {
        let plan = ssh_import::plan(text, env, |alias, hostname| {
            existing
                .iter()
                .any(|(name, host)| name == alias && host == hostname)
        })?;
        let mut candidates = Vec::with_capacity(plan.candidates.len());
        for candidate in plan.candidates {
            candidate.validate()?;
            candidates.push((Uuid::now_v7(), candidate));
        }
        let imported = self.vault.with_open(|vault| {
            // The check repeats under the lock, so two imports at once cannot store one host twice.
            let mut stored = names_of(&vault.hosts()?);
            let mut views = Vec::new();
            for (id, candidate) in candidates {
                if stored.iter().any(|(name, hostname)| {
                    *name == candidate.name && *hostname == candidate.hostname
                }) {
                    continue;
                }
                stored.push((candidate.name.clone(), candidate.hostname.clone()));
                views.push(write_host(vault, id, candidate, None)?);
            }
            Ok(views)
        })?;
        Ok(ImportResult {
            imported,
            skipped: plan.skipped,
        })
    }

    /// Connects to a host and opens its shell. It returns the session id.
    ///
    /// With `trust_host_key` false, an unknown host key fails with `host-key-unknown`, whose detail is the
    /// fingerprint. The UI asks the user to confirm it and calls again with `trust_host_key` true. That call stores
    /// the key in the vault only when it has the fingerprint the failure named. A changed key is `host-key-changed`,
    /// a hard block.
    ///
    /// Session events for this connect can arrive before the returned id reaches the UI. The UI should hold an
    /// event whose session id it does not know yet.
    ///
    /// # Errors
    ///
    /// Returns `vault-locked` or `vault-absent` when the vault is not open, `not-found` for an unknown host,
    /// `invalid-input` for a zero size, and the code for the failure otherwise.
    pub async fn connect(
        &self,
        host_id: &str,
        trust_host_key: bool,
        cols: u32,
        rows: u32,
    ) -> Result<String, CoreError> {
        let (host, options) = self.login(host_id, Some((cols, rows)))?;
        let verifier = self.verifier_for(host, trust_host_key);

        let session = Uuid::now_v7();
        let session_id = session.to_string();
        self.emit(state_event(&session_id, SessionState::Connecting, None))
            .await;

        let connection = match SshConnection::connect(options, verifier).await {
            Ok(connection) => connection,
            Err(error) => {
                if let SshError::HostKeyUnknown { fingerprint } = &error {
                    self.remember_fingerprint(host, fingerprint);
                }
                return Err(self.fail(&session_id, error).await);
            }
        };

        let (shell, shell_events) = match connection.open_shell(cols, rows).await {
            Ok(opened) => opened,
            Err(error) => return Err(self.fail(&session_id, error).await),
        };
        locked(&self.sessions).insert(session, SessionEntry { shell: Some(shell) });
        self.emit(state_event(&session_id, SessionState::Connected, None))
            .await;
        tokio::spawn(forward(
            session,
            session_id.clone(),
            shell_events,
            self.events_tx.clone(),
            Arc::clone(&self.sessions),
        ));
        Ok(session_id)
    }

    /// Writes input to a session's terminal. `data_b64` is the base64 of the bytes.
    ///
    /// # Errors
    ///
    /// Returns `not-found` for an unknown session, `session-closed` after the shell ended, and `invalid-input`
    /// for bad base64.
    pub async fn session_write(&self, session_id: &str, data_b64: &str) -> Result<(), CoreError> {
        let session = parse_id(session_id)?;
        // Typed input can hold a password, so it stays secret until it is sent.
        let data = SecretBytes::new(
            STANDARD
                .decode(data_b64)
                .map_err(|_| CoreError::of(ErrorCode::InvalidInput))?,
        );
        let shell = live_shell(&self.sessions, session)?;
        shell
            .write(data.expose_secret())
            .await
            .map_err(CoreError::from)
    }

    /// Resizes a session's terminal to `cols` by `rows` characters.
    ///
    /// # Errors
    ///
    /// Returns `not-found` for an unknown session, `session-closed` after the shell ended, and `invalid-input`
    /// for a zero size.
    pub async fn session_resize(
        &self,
        session_id: &str,
        cols: u32,
        rows: u32,
    ) -> Result<(), CoreError> {
        let session = parse_id(session_id)?;
        let shell = live_shell(&self.sessions, session)?;
        shell.resize(cols, rows).await.map_err(CoreError::from)
    }

    /// Closes a session and removes it. Closing a session whose shell already ended removes it too.
    ///
    /// # Errors
    ///
    /// Returns `not-found` for an unknown session.
    pub async fn session_close(&self, session_id: &str) -> Result<(), CoreError> {
        let session = parse_id(session_id)?;
        let entry = locked(&self.sessions)
            .remove(&session)
            .ok_or_else(|| CoreError::of(ErrorCode::NotFound))?;
        if let Some(shell) = entry.shell {
            shell.close().await.map_err(CoreError::from)?;
        }
        Ok(())
    }

    /// Opens an SFTP session to a host. It makes its own SSH connection with the host's stored credentials and the
    /// same known-host rules as [`Betterm::connect`]. It returns the SFTP session id.
    ///
    /// `trust_host_key` works as it does for connect. A `host-key-unknown` failure carries the fingerprint, and a
    /// retry with `trust_host_key` true trusts only that fingerprint.
    ///
    /// # Errors
    ///
    /// Returns `vault-locked` or `vault-absent` when the vault is not open, `not-found` for an unknown host, and the
    /// host key and authentication codes of connect. A failure of the SSH connection maps as it does for connect. A
    /// failed SFTP handshake is `sftp-failed` or `sftp-closed`.
    pub async fn sftp_open(
        &self,
        host_id: &str,
        trust_host_key: bool,
    ) -> Result<String, CoreError> {
        let (host, options) = self.login(host_id, None)?;
        let verifier = self.verifier_for(host, trust_host_key);
        match SftpClient::connect(options, verifier).await {
            Ok(client) => Ok(self.sftp.insert(client)),
            Err(error) => {
                if let SftpError::Ssh(SshError::HostKeyUnknown { fingerprint }) = &error {
                    self.remember_fingerprint(host, fingerprint);
                }
                Err(CoreError::from(error))
            }
        }
    }

    /// The login folder of an SFTP session, as the server resolves it.
    ///
    /// # Errors
    ///
    /// Returns `sftp-closed` for a closed or unknown session, and `sftp-failed` when the server cannot resolve it.
    pub async fn sftp_home(&self, sftp_id: &str) -> Result<String, CoreError> {
        self.sftp.home(sftp_id).await
    }

    /// Lists the entries of a remote folder, sorted by name. The `.` and `..` entries are not listed.
    ///
    /// # Errors
    ///
    /// Returns `sftp-closed` for a closed or unknown session, `invalid-path` for an empty path, `not-found` when the
    /// folder is missing, and `permission-denied` when it cannot be read.
    pub async fn sftp_list(
        &self,
        sftp_id: &str,
        path: &str,
    ) -> Result<Vec<SftpEntryView>, CoreError> {
        self.sftp.list(sftp_id, path).await
    }

    /// Downloads a remote file to a local path. The file arrives whole or not at all.
    ///
    /// # Errors
    ///
    /// Returns `sftp-closed` for a closed or unknown session, `invalid-path` for an empty path, `not-found` for a
    /// missing file, `permission-denied`, and `sftp-failed` for a transfer that does not complete or a file over
    /// 64 MiB.
    pub async fn sftp_download(
        &self,
        sftp_id: &str,
        remote_path: &str,
        local_path: &str,
    ) -> Result<(), CoreError> {
        self.sftp.download(sftp_id, remote_path, local_path).await
    }

    /// Uploads a local file to a remote path, replacing the remote file if it exists.
    ///
    /// # Errors
    ///
    /// Returns `sftp-closed` for a closed or unknown session, `invalid-path` for an empty path, `not-found` for a
    /// missing local file or remote folder, `permission-denied`, and `sftp-failed` for a file over 64 MiB or a
    /// transfer that does not complete.
    pub async fn sftp_upload(
        &self,
        sftp_id: &str,
        local_path: &str,
        remote_path: &str,
    ) -> Result<(), CoreError> {
        self.sftp.upload(sftp_id, local_path, remote_path).await
    }

    /// Creates a remote folder.
    ///
    /// # Errors
    ///
    /// Returns `sftp-closed` for a closed or unknown session, `path-exists` when the path is taken, `not-found` for a
    /// missing parent, and `permission-denied`.
    pub async fn sftp_mkdir(&self, sftp_id: &str, path: &str) -> Result<(), CoreError> {
        self.sftp.mkdir(sftp_id, path).await
    }

    /// Removes a remote file, or a remote folder when `is_dir` is true. A folder must be empty.
    ///
    /// # Errors
    ///
    /// Returns `sftp-closed` for a closed or unknown session, `not-found` for a missing path, `permission-denied`,
    /// and `sftp-failed` for a folder that is not empty.
    pub async fn sftp_remove(
        &self,
        sftp_id: &str,
        path: &str,
        is_dir: bool,
    ) -> Result<(), CoreError> {
        self.sftp.remove(sftp_id, path, is_dir).await
    }

    /// Renames or moves a remote path. An existing path at the target is never replaced.
    ///
    /// # Errors
    ///
    /// Returns `sftp-closed` for a closed or unknown session, `not-found` when the source is missing, `path-exists`
    /// when the target exists, and `permission-denied`.
    pub async fn sftp_rename(
        &self,
        sftp_id: &str,
        from_path: &str,
        to_path: &str,
    ) -> Result<(), CoreError> {
        self.sftp.rename(sftp_id, from_path, to_path).await
    }

    /// Closes an SFTP session and its connection. The id is `sftp-closed` from then on.
    ///
    /// # Errors
    ///
    /// Returns `sftp-closed` for a closed or unknown session.
    pub async fn sftp_close(&self, sftp_id: &str) -> Result<(), CoreError> {
        self.sftp.close(sftp_id).await
    }

    /// The id and the login options of a stored host. The vault gate comes first, so a locked vault is
    /// `vault-locked`. A `size` must be non-zero when it is given. A key login loads its key record here, and the
    /// options then hold the key until the caller has connected with them.
    fn login(
        &self,
        host_id: &str,
        size: Option<(u32, u32)>,
    ) -> Result<(Uuid, ConnectOptions), CoreError> {
        self.vault.with_open(|vault| {
            let host = parse_id(host_id)?;
            if size.is_some_and(|(cols, rows)| cols == 0 || rows == 0) {
                return Err(CoreError::of(ErrorCode::InvalidInput));
            }
            let stored = vault.get_host(host::item_id(host))?;
            let key = match key_of(&stored.auth) {
                Some(key_id) => vault.get_ssh_key(key_id)?,
                None => None,
            };
            Ok((host, host::login_options(stored, key)?))
        })
    }

    /// The verifier for one login to `host`. With `trust_host_key`, it trusts the fingerprint from the last
    /// unknown-key failure of that host, and the failure is consumed here, so one confirmation covers one attempt.
    fn verifier_for(&self, host: Uuid, trust_host_key: bool) -> Arc<ConnectVerifier> {
        let confirmed = if trust_host_key {
            locked(&self.pending_trust).remove(&host)
        } else {
            None
        };
        Arc::new(ConnectVerifier::new(Arc::clone(&self.vault), confirmed))
    }

    /// Keeps the fingerprint of an unknown key, so a confirmed retry can trust it.
    fn remember_fingerprint(&self, host: Uuid, fingerprint: &str) {
        locked(&self.pending_trust).insert(host, fingerprint.to_owned());
    }

    /// Sends one event. Without a receiver the event is dropped.
    async fn emit(&self, event: SessionEventView) {
        let _ = self.events_tx.send(event).await;
    }

    /// Reports a failed connect as an `error` state and returns its error.
    async fn fail(&self, session_id: &str, error: SshError) -> CoreError {
        let core = CoreError::from(error);
        self.emit(state_event(
            session_id,
            SessionState::Error,
            Some(core.code()),
        ))
        .await;
        core
    }
}

/// `not-implemented`, for a stored host the core cannot use, such as a prompt or an agent login.
fn not_implemented() -> CoreError {
    CoreError::of(ErrorCode::NotImplemented)
}

/// Stores one host with the records it refers to, and returns its view. The input is checked, and the view is
/// built, before any write, so a refused input writes nothing. Then the group is found or created, the key record of
/// a key login is stored, and the host is stored last. If that last write fails, the key record just stored is
/// released again.
fn write_host(
    vault: &mut Vault,
    id: Uuid,
    input: HostInput,
    kept: Option<VaultAuth>,
) -> Result<HostView, CoreError> {
    let host::HostRecords {
        mut host,
        key,
        group,
    } = host::host_records(id, input, kept)?;
    let view = host::host_view(&host, group.as_deref()).ok_or_else(not_implemented)?;
    if let Some(name) = &group {
        host.group = Some(group_id(vault, name)?);
    }
    let new_key = key.as_ref().map(|key| key.id);
    if let Some(key) = key {
        vault.put_ssh_key(key)?;
    }
    if let Err(error) = vault.put_host(host) {
        release_key(vault, new_key);
        return Err(error.into());
    }
    Ok(view)
}

/// The id of the stored group with this exact name. The group is created when no stored group has the name.
fn group_id(vault: &mut Vault, name: &str) -> Result<ItemId, CoreError> {
    if let Some(group) = vault.get_group_by_name(name)? {
        return Ok(group.id);
    }
    let id = host::item_id(Uuid::now_v7());
    vault.put_group(Group {
        id,
        name: name.to_owned(),
    })?;
    Ok(id)
}

/// The key record that a login refers to, or `None` for a login with no key.
fn key_of(auth: &VaultAuth) -> Option<ItemId> {
    match auth {
        VaultAuth::Key(key) => Some(*key),
        VaultAuth::Password(_) | VaultAuth::Prompt | VaultAuth::Agent => None,
    }
}

/// Removes the key record `key` when no host refers to it. A key that a host still refers to stays, and so does a
/// key that is already gone. A failure to remove is ignored: the change to the host is stored already, so the command
/// still succeeds, and the key stays as an unreferenced record.
fn release_key(vault: &mut Vault, key: Option<ItemId>) {
    if let Some(key) = key {
        let _ = vault.remove_ssh_key(key);
    }
}

/// The name and host name of each stored host.
fn names_of(hosts: &[VaultHost]) -> Vec<(String, String)> {
    hosts
        .iter()
        .map(|host| (host.name.clone(), host.hostname.clone()))
        .collect()
}

/// Parses an id from the UI. Anything that is not a UUID names nothing, so it is `not-found`.
fn parse_id(text: &str) -> Result<Uuid, CoreError> {
    Uuid::parse_str(text).map_err(|_| CoreError::of(ErrorCode::NotFound))
}

/// The shell of a session that is still open. The lock is released before the caller awaits.
fn live_shell(sessions: &Sessions, session: Uuid) -> Result<betterm_ssh::ShellSession, CoreError> {
    let table = locked(sessions);
    match table.get(&session) {
        None => Err(CoreError::of(ErrorCode::NotFound)),
        Some(SessionEntry { shell: None }) => Err(CoreError::of(ErrorCode::SessionClosed)),
        Some(SessionEntry { shell: Some(shell) }) => Ok(shell.clone()),
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use super::*;
    use crate::host::{AuthKind, HostAuth};
    use crate::ssh_import::tests::{Scratch, plain_key};
    use crate::vault::test_kdf;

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
}
