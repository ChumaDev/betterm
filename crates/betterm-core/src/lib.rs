#![forbid(unsafe_code)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]
//! Session manager and the single API surface that the Betterm UI calls.
//!
//! The Tauri shell calls [`Betterm`] and nothing below it. Its methods are the IPC commands of the contract: the
//! vault commands (`vault_status`, `create_vault`, `unlock_vault`, `lock_vault`, `restore_vault`), the seven session
//! and host commands (`list_hosts`, `add_host`, `remove_host`, `connect`, `session_write`, `session_resize`,
//! `session_close`), `update_host`, `stage_quick_connect`, `discard_quick_connect`, `import_ssh_config`, and the nine SFTP commands (`sftp_open`, `sftp_home`,
//! `sftp_list`, `sftp_download`, `sftp_upload`, `sftp_mkdir`, `sftp_remove`, `sftp_rename`, `sftp_close`). Session
//! events arrive on the receiver that [`Betterm::event_receiver`] returns. Errors are [`CoreError`] values, which
//! serialize as `{ code, detail }`.
//!
//! Hosts and known host keys are stored in the vault file (ADR 0002, ADR 0006). The vault is locked until the user
//! unlocks it, and while it is locked the host commands return `vault-locked`. The open shells and SFTP sessions are
//! held in memory. A key login is stored in its own key record, and a group name in a group record, both in the vault.
//! Connecting loads the key record of a login for one connection only.

mod error;
mod facade;
mod fork;
mod host;
mod i18n;
mod idle;
mod known_hosts;
mod session;
mod sftp;
mod ssh_config;
mod ssh_import;
mod vault;

pub use betterm_secret::SecretString;
pub use betterm_vault::RecoveryCode;
pub use error::{CoreError, ErrorCode};
pub use facade::{
    Betterm, FolderSyncPass, FolderSyncTimer, PROPOSED_RETRY, RetryPolicy, SyncTrigger,
};
pub use fork::{FieldView, ForkHeadView, ForkKind, ForkReview, ForkSummary};
pub use host::{AuthKind, HostAuth, HostInput, HostView};
pub use i18n::describe_sync_error;
pub use known_hosts::KnownHostView;
pub use session::{SessionEventView, SessionState};
pub use sftp::{SftpEntryView, SftpKind};
pub use ssh_import::{ImportResult, SkipReason, SkippedHost};
pub use vault::VaultStatus;
