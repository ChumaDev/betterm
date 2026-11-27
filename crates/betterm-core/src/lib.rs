#![forbid(unsafe_code)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]
//! Session manager and the single API surface that the Betterm UI calls.
//!
//! The Tauri shell calls [`Betterm`] and nothing below it. Its methods are the seven IPC commands of the contract
//! (`list_hosts`, `add_host`, `remove_host`, `connect`, `session_write`, `session_resize`, `session_close`). Session
//! events arrive on the receiver that [`Betterm::event_receiver`] returns. Errors are [`CoreError`] values, which
//! serialize as `{ code, detail }`.
//!
//! In this slice hosts, their secrets, and the known-host keys live in memory only. Vault persistence is M1.

mod error;
mod facade;
mod host;
mod i18n;
mod known_hosts;
mod session;

pub use error::{CoreError, ErrorCode};
pub use facade::Betterm;
pub use host::{AuthKind, HostAuth, HostInput, HostView};
pub use i18n::describe_sync_error;
pub use session::{SessionEventView, SessionState};
