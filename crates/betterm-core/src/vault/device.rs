//! The device's writer identifier (ADR 0011, D2 and D3). It is local state: it lives in a file beside the vault file, and
//! it is not part of the vault file, which is copied between devices. The first use creates it.

use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use betterm_sync::WriterId;

use super::state_file::{create_synced, link_or_exists, read_text, unique_beside};
use super::*;

impl VaultSlot {
    /// This device's writer identifier. It is created on first use, and kept in `<vault file>.writer`.
    ///
    /// # Errors
    ///
    /// Returns `vault-io` when the file cannot be read or written, and `vault-integrity` when it does not hold a writer.
    pub(crate) fn device_writer(&self) -> Result<WriterId, CoreError> {
        let path = writer_path(self.path.as_deref())?;
        match read_text(&path)? {
            Some(text) => parse_writer(text.trim()),
            None => create_writer(&path),
        }
    }
}

fn writer_path(vault: Option<&Path>) -> Result<PathBuf, CoreError> {
    let vault = vault.ok_or_else(|| CoreError::of(ErrorCode::VaultIo))?;
    let mut name = vault.as_os_str().to_owned();
    name.push(".writer");
    Ok(PathBuf::from(name))
}

/// Creates the writer file without replacing one. The text is synced under a temporary name of this call, and that file
/// is then given the final name, so a crash leaves either no file or the whole writer (ADR 0011, D13). A file that is
/// there already holds the writer to use.
fn create_writer(path: &Path) -> Result<WriterId, CoreError> {
    let writer = betterm_vault::new_writer().map_err(CoreError::from)?;
    let mut text = to_hex(writer.as_bytes());
    text.push('\n');
    let temp = unique_beside(path);
    let named = create_synced(&temp, &text).and_then(|()| link_or_exists(&temp, path));
    let _ = fs::remove_file(&temp);
    if named? {
        Ok(writer)
    } else {
        let text = read_text(path)?.ok_or_else(|| CoreError::of(ErrorCode::VaultIo))?;
        parse_writer(text.trim())
    }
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

/// The 16 bytes of 32 lowercase hex digits, or `None` for anything else. Capitals are refused, because the device writes
/// lowercase and a file in another form is not one it wrote. Every character is checked before `from_str_radix`, which
/// would otherwise accept a sign.
pub(crate) fn from_hex16(text: &str) -> Option<[u8; 16]> {
    let bytes = from_hex_bytes(text)?;
    <[u8; 16]>::try_from(bytes.as_slice()).ok()
}

/// The bytes of an even number of lowercase hex digits, or `None` for anything else.
pub(crate) fn from_hex_bytes(text: &str) -> Option<Vec<u8>> {
    let lowercase = text
        .bytes()
        .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte));
    if !lowercase || !text.len().is_multiple_of(2) {
        return None;
    }
    (0..text.len())
        .step_by(2)
        .map(|index| u8::from_str_radix(text.get(index..index + 2)?, 16).ok())
        .collect()
}
