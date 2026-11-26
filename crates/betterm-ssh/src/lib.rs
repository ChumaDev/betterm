#![forbid(unsafe_code)]
//! SSH connections for Betterm, built on russh.
//!
//! Host key verification is mandatory. The connection calls a
//! [`HostKeyVerifier`] during the handshake and refuses to authenticate unless
//! the verifier trusts the key. No accept-any mode exists.

mod connection;
mod error;
mod host_key;

pub use connection::SshConnection;
pub use error::SshError;
pub use host_key::{HostKey, HostKeyStatus, HostKeyVerifier};
