//! Reading a vault file and writing it atomically: a temporary file, then a rename (ADR 0006, write rules).

use std::path::PathBuf;

use super::*;

/// Reads a whole file. A missing file is `NotFound`; any other failure keeps only its kind.
pub(crate) fn read(path: &Path) -> Result<Vec<u8>, VaultError> {
    fs::read(path).map_err(|error| match error.kind() {
        io::ErrorKind::NotFound => VaultError::NotFound,
        kind => VaultError::Io(kind),
    })
}

/// Reports whether something already exists at `path`. A symbolic link counts as existing.
pub(crate) fn exists(path: &Path) -> Result<bool, VaultError> {
    match fs::symlink_metadata(path) {
        Ok(_) => Ok(true),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(VaultError::Io(error.kind())),
    }
}

/// Writes `bytes` to `path` atomically: a temporary file beside it is written and synced, renamed over
/// `path`, and the directory is synced where the platform allows it. A failure leaves the old file in
/// place and removes the temporary file.
pub(crate) fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), VaultError> {
    let (temp, parent) = temp_beside(path)?;

    // A stale temporary file from an interrupted write is replaced.
    let _ = fs::remove_file(&temp);
    let result = write_temp_then_rename(&temp, path, parent, bytes);
    if let Err(error) = result {
        let _ = fs::remove_file(&temp);
        return Err(VaultError::Io(error.kind()));
    }
    Ok(())
}

/// The temporary name beside `path`, and the folder that holds both.
fn temp_beside(path: &Path) -> Result<(PathBuf, &Path), VaultError> {
    let file_name = path
        .file_name()
        .ok_or(VaultError::Io(io::ErrorKind::InvalidInput))?;
    let parent = match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => Path::new("."),
    };
    let mut temp_name = std::ffi::OsString::from(".");
    temp_name.push(file_name);
    temp_name.push(".tmp");
    Ok((parent.join(temp_name), parent))
}

/// Writes `bytes` to `path` only when nothing is there. The bytes go to a temporary file beside `path`, which is then
/// hard-linked to `path`. A link never replaces a file, so of two devices that write the same name, one is refused
/// (ADR 0007, no-replace create).
pub(crate) fn write_new(path: &Path, bytes: &[u8]) -> Result<(), VaultError> {
    let (temp, parent) = temp_beside(path)?;
    let _ = fs::remove_file(&temp);
    let result = write_temp_then_link(&temp, path, parent, bytes);
    let _ = fs::remove_file(&temp);
    result.map_err(|error| match error.kind() {
        io::ErrorKind::AlreadyExists => VaultError::AlreadyExists,
        kind => VaultError::Io(kind),
    })
}

fn write_temp_then_link(temp: &Path, path: &Path, parent: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = open_new_private(temp)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    drop(file);
    fs::hard_link(temp, path)?;
    if let Ok(directory) = File::open(parent) {
        let _ = directory.sync_all();
    }
    Ok(())
}

pub(super) fn write_temp_then_rename(
    temp: &Path,
    path: &Path,
    parent: &Path,
    bytes: &[u8],
) -> io::Result<()> {
    let mut file = open_new_private(temp)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    drop(file);
    fs::rename(temp, path)?;
    // Syncing the directory makes the rename durable. Some platforms cannot open a directory, so a
    // failure here is not reported: the rename has already happened.
    if let Ok(directory) = File::open(parent) {
        let _ = directory.sync_all();
    }
    Ok(())
}

/// Creates a new file that only the owner can read or write, where the platform has such permissions.
pub(super) fn open_new_private(path: &Path) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.open(path)
}
