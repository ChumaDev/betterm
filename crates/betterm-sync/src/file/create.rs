//! The no-replace write of the folder backend (ADR 0007, Folder layout: a record file is moved into place without
//! replacing an existing file). The bytes go to a temporary name in the same folder and are synced there. A hard link
//! then gives them the final name. A hard link fails when the final name exists, so an existing file is never replaced,
//! and a reader never sees a partial file under a final name.
//!
//! The hard link is the implementer's choice for open question Q6 in the design notes. The maintainer has not decided it.

use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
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

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Writes `bytes` to `dir/name` unless that name already exists. Every failure is `Unavailable`, and the folder is left
/// as it was: the temporary name is removed on every path.
pub fn create_new(dir: &Path, name: &str, bytes: &[u8]) -> Result<Created, SyncError> {
    let temp = dir.join(temp_name());
    let outcome = write_temp(&temp, bytes).and_then(|()| link(&temp, &dir.join(name)));
    let _ = fs::remove_file(&temp);
    outcome
}

fn write_temp(path: &Path, bytes: &[u8]) -> Result<(), SyncError> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(path).map_err(|_| SyncError::Unavailable)?;
    file.write_all(bytes)
        .and_then(|()| file.sync_all())
        .map_err(|_| SyncError::Unavailable)
}

fn link(temp: &Path, target: &Path) -> Result<Created, SyncError> {
    match fs::hard_link(temp, target) {
        Ok(()) => Ok(Created::New),
        Err(error) if error.kind() == ErrorKind::AlreadyExists => Ok(Created::Existing),
        Err(_) => Err(SyncError::Unavailable),
    }
}

/// A name no other write in this process or the last run uses. It starts with a dot, so no name grammar parses it.
fn temp_name() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_nanos());
    let count = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    format!(".tmp-{}-{nanos}-{count}", std::process::id())
}
