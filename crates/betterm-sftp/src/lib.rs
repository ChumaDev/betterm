#![forbid(unsafe_code)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]
//! SFTP client for Betterm, built on betterm-ssh and russh-sftp.
//!
//! [`SftpClient::connect`] takes the same options and host key verifier as `betterm_ssh::SshConnection::connect`.
//! It opens its own SSH connection, starts the `sftp` subsystem, and wraps the russh-sftp client. russh and
//! russh-sftp types do not appear in this API (ADR 0001, rule 4 of the stack rules). The crate manages neither
//! the host keys nor the stored credentials. It only uses what the caller passes in.
//!
//! Paths are strings. A remote path that is relative is relative to the login folder. A local path is a path on
//! this system. Every operation checks that a path is not empty and has no NUL byte. A file transfer streams
//! through a fixed 64 KiB buffer, and a file larger than 100 MiB is refused.
//!
//! Not in this crate yet: transfer progress, cancellation, and resume (ARCHITECTURE section 5.3).

mod client;
mod entry;
mod error;
mod path;

pub use client::SftpClient;
pub use entry::{EntryKind, SftpEntry};
pub use error::SftpError;
