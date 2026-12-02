//! The device's writer identifier (ADR 0011, D2 and D3). It is local state: it lives in a file beside the vault file, and
//! it is not part of the vault file, which is copied between devices. The first use creates it.

use std::fmt::Write as _;
use std::fs;
use std::io::ErrorKind;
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

/// Creates the writer file without replacing one. The text is written to a temporary file first, and the file is linked
/// into place, so a crash leaves either no file or the whole writer. A file that appears in the meantime holds the writer to use.
fn create_writer(path: &Path) -> Result<WriterId, CoreError> {
    let writer = betterm_vault::new_writer().map_err(CoreError::from)?;
    let mut text = to_hex(writer.as_bytes());
    text.push('\n');
    let mut temp_name = path.as_os_str().to_owned();
    temp_name.push(".tmp");
    let temp = PathBuf::from(temp_name);
    let _ = fs::remove_file(&temp);
    let written = fs::write(&temp, text.as_bytes()).map_err(|_| CoreError::of(ErrorCode::VaultIo));
    let linked = written.and_then(|()| match fs::hard_link(&temp, path) {
        Ok(()) => Ok(writer),
        Err(error) if error.kind() == ErrorKind::AlreadyExists => {
            let text = fs::read_to_string(path).map_err(|_| CoreError::of(ErrorCode::VaultIo))?;
            parse_writer(text.trim())
        }
        Err(_) => Err(CoreError::of(ErrorCode::VaultIo)),
    });
    let _ = fs::remove_file(&temp);
    linked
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
    let lowercase = text
        .bytes()
        .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte));
    if text.len() != 32 || !lowercase {
        return None;
    }
    let mut bytes = [0u8; 16];
    for (index, byte) in bytes.iter_mut().enumerate() {
        *byte = u8::from_str_radix(text.get(index * 2..index * 2 + 2)?, 16).ok()?;
    }
    Some(bytes)
}
