//! The API surface for the UI layer: [`Betterm`], the one type the Tauri shell calls.

use core::fmt;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use betterm_crypto::constants::DESKTOP_KDF_DEFAULTS;
use betterm_sftp::SftpClient;
use tokio::sync::mpsc;
use uuid::Uuid;

use crate::error::{CoreError, ErrorCode};
use crate::idle::{DEFAULT_AUTO_LOCK, IdleTimer};
use crate::session::{SessionEventView, Sessions, locked};
use crate::sftp::SftpSessions;
use crate::vault::VaultSlot;

mod attempts;
mod connect;
mod folder;
mod folder_join;
mod folder_manifest;
mod folder_pass;
mod folder_pending;
mod folder_records;
mod folder_sync;
mod folder_timer;
mod sync_retry;

pub use folder_pass::FolderSyncPass;
pub use folder_timer::{FolderSyncTimer, SyncTrigger};
pub use sync_retry::{PROPOSED_RETRY, RetryPolicy};
mod fork;
mod hosts;
mod import;
mod known;
mod login;
mod quick;
mod session_io;
mod sftp;
mod vault_cmds;

#[cfg(test)]
mod auto_lock_tests;
#[cfg(test)]
mod folder_tests;
#[cfg(test)]
mod tests;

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
    /// The Quick connect targets that are staged now. They are held in memory only, and a lock forgets them all.
    quick: Mutex<HashMap<Uuid, quick::QuickHost>>,
    /// The connection attempts in progress. A discard cancels the attempts of its target, and a lock cancels them all.
    attempts: attempts::Attempts,
    sessions: Sessions,
    sftp: SftpSessions<SftpClient>,
    events_tx: mpsc::Sender<SessionEventView>,
    events_rx: Mutex<Option<mpsc::Receiver<SessionEventView>>>,
    /// The auto-lock count (docs/DESIGN.md section 5.15). The UI's activity reports restart it.
    idle: Mutex<IdleTimer>,
    /// Held while a folder operation starts, so two operations of this vault do not start together. A call that a deadline
    /// cut may still finish (ARCHITECTURE section 10).
    folder_gate: tokio::sync::Mutex<()>,
    /// The longest a folder operation of this vault runs before it counts as unreachable (ADR 0011, D12).
    pass_deadline: Duration,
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

    /// Sets the deadline of the public folder operations. The tests use a short one.
    #[cfg(test)]
    pub(crate) fn with_pass_deadline(mut self, deadline: Duration) -> Self {
        self.pass_deadline = deadline;
        self
    }

    /// Changes the deadline of the public folder operations in place. A test uses it for a call that must run on a real folder,
    /// which a short deadline could cut on a slow machine.
    #[cfg(test)]
    pub(crate) fn set_pass_deadline(&mut self, deadline: Duration) {
        self.pass_deadline = deadline;
    }

    fn with_slot(vault: VaultSlot) -> Self {
        let (events_tx, events_rx) = mpsc::channel(EVENT_BUFFER);
        Self {
            vault: Arc::new(vault),
            pending_trust: Mutex::new(HashMap::new()),
            quick: Mutex::new(HashMap::new()),
            attempts: attempts::Attempts::default(),
            sessions: Arc::new(Mutex::new(HashMap::new())),
            sftp: SftpSessions::default(),
            events_tx,
            events_rx: Mutex::new(Some(events_rx)),
            idle: Mutex::new(IdleTimer::new(Some(DEFAULT_AUTO_LOCK), Instant::now())),
            folder_gate: tokio::sync::Mutex::new(()),
            pass_deadline: folder_timer::PASS_DEADLINE,
        }
    }

    /// This device's writer identifier (ADR 0011, D2 and D3), created on first use beside the vault file. A folder backend
    /// that writes this device's manifests is built with it.
    ///
    /// # Errors
    ///
    /// Returns `vault-io` when the writer file cannot be read or written, and `vault-integrity` when it holds no writer.
    pub fn device_writer(&self) -> Result<betterm_sync::WriterId, CoreError> {
        self.vault.device_writer()
    }

    /// Takes the session event receiver. It returns `Some` once, and the shell forwards events into it. The
    /// receiver must be drained: while it is full, output waits.
    #[must_use]
    pub fn event_receiver(&self) -> Option<mpsc::Receiver<SessionEventView>> {
        locked(&self.events_rx).take()
    }
}

/// Parses an id from the UI. Anything that is not a UUID names nothing, so it is `not-found`.
fn parse_id(text: &str) -> Result<Uuid, CoreError> {
    Uuid::parse_str(text).map_err(|_| CoreError::of(ErrorCode::NotFound))
}

/// `not-implemented`, for a stored host that has no view yet: a prompt login, or an agent login, because the
/// contract has no kind for either.
fn not_implemented() -> CoreError {
    CoreError::of(ErrorCode::NotImplemented)
}
