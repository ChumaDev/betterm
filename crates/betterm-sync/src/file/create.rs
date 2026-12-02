//! The no-replace write of the folder backend (ADR 0007, Folder layout: a record file is moved into place without
//! replacing an existing file). The bytes go to a temporary name in the same folder and are synced there. A hard link
//! then gives them the final name. A hard link fails when the final name exists, so an existing file is never replaced,
//! and a reader never sees a partial file under a final name. On Unix the folder is synced after the link, so the new
//! name survives a power loss before the caller is told the file was created.
//!
//! When the call returns `Unavailable` after the link was made, the state is unknown: the file may be stored under its
//! final name. A retry with the same bytes then returns `Created::Existing`, and the caller compares the bytes.
//!
//! The hard link is the implementer's choice for open question Q6. The maintainer has not decided it. Where a file system
//! has no hard links, the name is given by a rename after an existence check (see `write_linked`).

use std::fs::{self, File, OpenOptions};
use std::io::{self, ErrorKind, Write};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::SyncError;

/// The outcome of a no-replace create.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Created {
    /// The name was free, and it now holds the bytes.
    New,
    /// The name was taken. The file under it was left untouched.
    Existing,
}

/// The prefix of every temporary name. It starts with a dot, so no name grammar parses it, and a listing skips it.
pub const TEMP_PREFIX: &str = ".tmp-";

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Writes `bytes` to `dir/name` unless that name already exists. `name` must come from the name functions in `names`,
/// so it is never a path.
///
/// Only a temporary file that this call created is removed. A name that another writer holds is never deleted.
pub fn create_new(dir: &Path, name: &str, bytes: &[u8]) -> Result<Created, SyncError> {
    let temp = dir.join(temp_name());
    let mut file = open_temp(&temp)?;
    let outcome = write_link_sync(&mut file, &temp, dir, name, bytes);
    drop(file);
    let _ = fs::remove_file(&temp);
    outcome
}

fn open_temp(path: &Path) -> Result<File, SyncError> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.open(path).map_err(|_| SyncError::Unavailable)
}

fn write_link_sync(
    file: &mut File,
    temp: &Path,
    dir: &Path,
    name: &str,
    bytes: &[u8],
) -> Result<Created, SyncError> {
    write_linked(file, temp, dir, name, bytes, |from, to| {
        fs::hard_link(from, to)
    })
}

/// Writes the bytes, then gives them the final name through `link`. Where `link` fails for a reason other than an existing
/// name, such as a file system without hard links (FAT, some network mounts), the name is given by a rename after an
/// existence check. That is the fallback the vault file uses (betterm-vault file/disk.rs), and its check leaves a window of
/// the width of the check.
fn write_linked(
    file: &mut File,
    temp: &Path,
    dir: &Path,
    name: &str,
    bytes: &[u8],
    link: impl Fn(&Path, &Path) -> io::Result<()>,
) -> Result<Created, SyncError> {
    file.write_all(bytes)
        .and_then(|()| file.sync_all())
        .map_err(|_| SyncError::Unavailable)?;
    let target = dir.join(name);
    match link(temp, &target) {
        Ok(()) => {
            sync_dir(dir)?;
            Ok(Created::New)
        }
        Err(error) if error.kind() == ErrorKind::AlreadyExists => Ok(Created::Existing),
        Err(_) => {
            if target.symlink_metadata().is_ok() {
                return Ok(Created::Existing);
            }
            fs::rename(temp, &target).map_err(|_| SyncError::Unavailable)?;
            sync_dir(dir)?;
            Ok(Created::New)
        }
    }
}

#[cfg(unix)]
fn sync_dir(dir: &Path) -> Result<(), SyncError> {
    File::open(dir)
        .and_then(|folder| folder.sync_all())
        .map_err(|_| SyncError::Unavailable)
}

/// Windows has no way to sync a folder through std, so the link is the only durability step there.
#[cfg(not(unix))]
fn sync_dir(_dir: &Path) -> Result<(), SyncError> {
    Ok(())
}

/// A name that no other write in this process or an earlier run uses.
fn temp_name() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_nanos());
    let count = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    format!("{TEMP_PREFIX}{}-{nanos}-{count}", std::process::id())
}

#[cfg(test)]
mod tests;
