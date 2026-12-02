//! The device's writer identifier (ADR 0011, D2 and D3). It is local state: it lives in a file beside the vault file, and
//! it is not part of the vault file, which is copied between devices. The first use creates it.

use std::fmt::Write as _;
use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

use betterm_sync::WriterId;

use super::*;

impl VaultSlot {
    /// This device's writer identifier. It is created on first use, and kept in `<vault file>.writer`.
    ///
    /// # Errors
    ///
    /// Returns `vault-io` when the file cannot be read or written, and `vault-integrity` when it does not hold a writer.
    pub(crate) fn device_writer(&self) -> Result<WriterId, CoreError> {
        let path = writer_path(self.path.as_deref())?;
        match fs::read_to_string(&path) {
            Ok(text) => parse_writer(text.trim()),
            Err(error) if error.kind() == ErrorKind::NotFound => create_writer(&path),
            Err(_) => Err(CoreError::of(ErrorCode::VaultIo)),
        }
    }
}

fn writer_path(vault: Option<&Path>) -> Result<PathBuf, CoreError> {
    let vault = vault.ok_or_else(|| CoreError::of(ErrorCode::VaultIo))?;
    let mut name = vault.as_os_str().to_owned();
    name.push(".writer");
    Ok(PathBuf::from(name))
}

/// Creates the writer file without replacing one. A file that appears in the meantime holds the writer to use.
fn create_writer(path: &Path) -> Result<WriterId, CoreError> {
    let writer = betterm_vault::new_writer().map_err(CoreError::from)?;
    let mut text = to_hex(writer.as_bytes());
    text.push('\n');
    let mut file = match OpenOptions::new().write(true).create_new(true).open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == ErrorKind::AlreadyExists => {
            let text = fs::read_to_string(path).map_err(|_| CoreError::of(ErrorCode::VaultIo))?;
            return parse_writer(text.trim());
        }
        Err(_) => return Err(CoreError::of(ErrorCode::VaultIo)),
    };
    file.write_all(text.as_bytes())
        .and_then(|()| file.sync_all())
        .map_err(|_| CoreError::of(ErrorCode::VaultIo))?;
    Ok(writer)
}

fn parse_writer(text: &str) -> Result<WriterId, CoreError> {
    from_hex16(text)
        .map(WriterId::from_bytes)
        .ok_or_else(|| CoreError::of(ErrorCode::VaultIntegrity))
}

/// Lowercase hex of `bytes`.
pub(crate) fn to_hex(bytes: &[u8]) -> String {
    let mut text = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let _ = write!(text, "{byte:02x}");
    }
    text
}

/// The 16 bytes of 32 lowercase hex digits, or `None` for anything else.
pub(crate) fn from_hex16(text: &str) -> Option<[u8; 16]> {
    if text.len() != 32 || !text.is_ascii() {
        return None;
    }
    let mut bytes = [0u8; 16];
    for (index, byte) in bytes.iter_mut().enumerate() {
        *byte = u8::from_str_radix(text.get(index * 2..index * 2 + 2)?, 16).ok()?;
    }
    Some(bytes)
}
