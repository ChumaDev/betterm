//! Local state files beside the vault file: `.writer`, `.folder`, `.published`, `.missing` and `.pending`. Each one is
//! written whole. The text goes to a temporary name of its own and is synced there, the name is moved into place, and
//! the folder is synced where the platform allows it. A crash leaves the old text or the new one, never a partial file
//! (ADR 0011, D13 and D14).

use std::fs::{self, File, OpenOptions};
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::error::{CoreError, ErrorCode};

static COUNTER: AtomicU64 = AtomicU64::new(0);

/// The text of a state file, or `None` when the file does not exist.
pub(crate) fn read_text(path: &Path) -> Result<Option<String>, CoreError> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(_) => Err(CoreError::of(ErrorCode::VaultIo)),
    }
}

/// Replaces the file at `path` with `text`, through a synced temporary file of this call.
pub(crate) fn write_replace(path: &Path, text: &str) -> Result<(), CoreError> {
    let temp = unique_beside(path);
    let result = write_synced(&temp, text).and_then(|()| fs::rename(&temp, path));
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result.map_err(|_| CoreError::of(ErrorCode::VaultIo))?;
    sync_parent(path);
    Ok(())
}

/// Creates `path` with `text` and syncs it. It fails when `path` already exists, so the caller's own temporary name is
/// never replaced.
pub(crate) fn create_synced(path: &Path, text: &str) -> Result<(), CoreError> {
    write_synced(path, text).map_err(|_| CoreError::of(ErrorCode::VaultIo))
}

/// Gives `temp` the name `path` unless `path` exists, and says whether it did. A file system without hard links gets the
/// name by a rename after an existence check, which leaves a window of the width of that check (the vault file has the
/// same fallback, betterm-vault file/disk.rs).
pub(crate) fn link_or_exists(temp: &Path, path: &Path) -> Result<bool, CoreError> {
    match fs::hard_link(temp, path) {
        Ok(()) => Ok(true),
        Err(error) if error.kind() == ErrorKind::AlreadyExists => Ok(false),
        Err(_) => {
            if path.try_exists().unwrap_or(true) {
                return Ok(false);
            }
            fs::rename(temp, path)
                .map(|()| true)
                .map_err(|_| CoreError::of(ErrorCode::VaultIo))
        }
    }
}

/// A temporary name beside `path` that no other call of this process or of an earlier one uses.
pub(crate) fn unique_beside(path: &Path) -> PathBuf {
    let count = COUNTER.fetch_add(1, Ordering::Relaxed);
    let mut name = path.as_os_str().to_owned();
    name.push(format!(".{}-{count}.tmp", std::process::id()));
    PathBuf::from(name)
}

fn write_synced(path: &Path, text: &str) -> io::Result<()> {
    // The state files hold header copies and the folder path, so they are private to the user, as the vault file is.
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(path)?;
    file.write_all(text.as_bytes())?;
    file.sync_all()
}

/// Syncs the folder that holds `path`, so that the new name survives a power loss. Windows has no such call in std.
fn sync_parent(path: &Path) {
    if let Some(parent) = path.parent().filter(|_| cfg!(unix)) {
        let _ = File::open(parent).and_then(|directory| directory.sync_all());
    }
}
