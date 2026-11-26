#![forbid(unsafe_code)]
//! SFTP client for Betterm, built on betterm-ssh and russh-sftp.
//!
//! Placeholder. M1 adds listing, transfer, rename, and delete.

mod client;
mod error;

pub use client::SftpClient;
pub use error::SftpError;
