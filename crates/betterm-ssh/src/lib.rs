#![forbid(unsafe_code)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]
//! SSH connections for Betterm, built on russh.
//!
//! Host key verification is mandatory. [`SshConnection::connect`] calls a [`HostKeyVerifier`] during the
//! handshake and refuses to authenticate unless the verifier trusts the key. No accept-any mode exists.
//!
//! A caller builds [`ConnectOptions`] from a host, a port, a user name, and [`Credentials`]. It connects, then
//! opens a shell with [`SshConnection::open_shell`], or starts a subsystem such as `sftp` with
//! [`SshConnection::open_subsystem`], which returns a [`SubsystemStream`] of bytes. The [`ShellSession`] it gets
//! back writes, resizes, and closes the shell, and the [`SessionEvent`] receiver carries the output and the end
//! of the shell. russh types do not appear in this API (ADR 0001, rule 4 of the stack rules).
//!
//! # Secrets
//!
//! Passwords and private key bytes are [`betterm_secret::SecretString`] and [`betterm_secret::SecretBytes`].
//! They are dropped when authentication ends. Terminal input is held as secret bytes until it is sent, because
//! a user may type a password into a shell.
//!
//! Two copies stay outside the reach of this crate's zeroization (ADR 0009, known gaps). The first is the owned
//! `String` that russh's password API takes, which russh drops without zeroizing it. The second is the parsed
//! private key, which lives in russh while the connection authenticates. This crate does not verify whether
//! ssh-key zeroizes it on drop. Output events are plain bytes, because they are terminal output and not secret
//! values.

mod connection;
mod error;
mod host_key;
mod options;
mod shell;
mod subsystem;

pub use connection::SshConnection;
pub use error::SshError;
pub use host_key::{HostKey, HostKeyStatus, HostKeyVerifier};
pub use options::{ConnectOptions, Credentials, DEFAULT_CONNECT_TIMEOUT};
pub use shell::{CloseReason, SessionEvent, ShellSession};
pub use subsystem::SubsystemStream;
