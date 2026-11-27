#![forbid(unsafe_code)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]
//! Session manager and the single API surface that the Betterm UI calls.
//!
//! The Tauri shell calls [`Betterm`] and nothing below it. Its methods are the IPC commands of the contract: the
//! seven session and host commands (`list_hosts`, `add_host`, `remove_host`, `connect`, `session_write`,
//! `session_resize`, `session_close`), `update_host`, `import_ssh_config`, and the nine SFTP commands
//! (`sftp_open`, `sftp_home`, `sftp_list`, `sftp_download`, `sftp_upload`, `sftp_mkdir`, `sftp_remove`,
//! `sftp_rename`, `sftp_close`). Session events arrive on the receiver that [`Betterm::event_receiver`] returns.
//! Errors are [`CoreError`] values, which serialize as `{ code, detail }`.
//!
//! In this slice hosts, their secrets, the known-host keys, and the open sessions live in memory only. Vault
//! persistence is M1. Nothing is written to disk, and an import only reads files.

mod error;
mod facade;
mod host;
mod i18n;
mod known_hosts;
mod session;
mod sftp;
mod ssh_config;
mod ssh_import;

pub use error::{CoreError, ErrorCode};
pub use facade::Betterm;
pub use host::{AuthKind, HostAuth, HostInput, HostView};
pub use i18n::describe_sync_error;
pub use session::{SessionEventView, SessionState};
pub use sftp::{SftpEntryView, SftpKind};
pub use ssh_import::{ImportResult, SkipReason, SkippedHost};
