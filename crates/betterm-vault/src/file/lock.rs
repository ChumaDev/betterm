//! The exclusive lock of an open vault. A vault file is rewritten whole on every commit, so two handles to one file
//! would drop each other's records. The handle that holds this lock is the only writer of the file on this device.
//!
//! The lock is taken on a file beside the vault, not on the vault file. A commit replaces the vault file by a rename,
//! so a lock on the vault file would stay on the old file. The lock file is never removed: removing it would let a
//! second handle lock a new file while the first still holds the old one.

use std::fs::{File, OpenOptions, TryLockError};
use std::io;
use std::path::{Path, PathBuf};

use crate::VaultError;

/// The lock held by an open vault. It is released when it is dropped.
#[derive(Debug)]
pub(crate) struct VaultLock {
    _file: File,
}

impl VaultLock {
    /// Takes the exclusive lock of the vault at `path`, without waiting.
    ///
    /// # Errors
    ///
    /// Returns [`VaultError::Busy`] when another handle holds the lock, and [`VaultError::Io`] when the lock file
    /// cannot be opened or the file system refuses the lock. The vault file is not read or written here.
    pub(crate) fn acquire(path: &Path) -> Result<Self, VaultError> {
        let lock_path = lock_beside(path)?;
        let mut options = OpenOptions::new();
        options.write(true).create(true).truncate(false);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let file = options
            .open(&lock_path)
            .map_err(|error| VaultError::Io(error.kind()))?;
        match file.try_lock() {
            Ok(()) => Ok(Self { _file: file }),
            Err(TryLockError::WouldBlock) => Err(VaultError::Busy),
            Err(TryLockError::Error(error)) => Err(VaultError::Io(error.kind())),
        }
    }
}

/// The lock file beside `path`: the vault's file name with a leading dot and a `.lock` suffix.
fn lock_beside(path: &Path) -> Result<PathBuf, VaultError> {
    let file_name = path
        .file_name()
        .ok_or(VaultError::Io(io::ErrorKind::InvalidInput))?;
    let parent = match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => Path::new("."),
    };
    let mut lock_name = std::ffi::OsString::from(".");
    lock_name.push(file_name);
    lock_name.push(".lock");
    Ok(parent.join(lock_name))
}
