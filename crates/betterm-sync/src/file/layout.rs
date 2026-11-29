//! The folder layout (ADR 0007, Folder layout): the four folders of a folder vault and the operations on them. Each
//! operation names a folder and a file. The file names come from the name functions in `names`, so a caller cannot put
//! a path separator into a name through this API.

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use super::create::{self, Created};
use crate::SyncError;

/// One of the folders of a folder vault.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Subdir {
    /// `records`: one file per record, never modified.
    Records,
    /// `headers`: header files, one per header revision and writer.
    Headers,
    /// `headers/archive`: headers that a fork moved out of the way.
    Archive,
    /// `manifests`: manifest files, one per sequence and writer.
    Manifests,
}

impl Subdir {
    fn relative(self) -> &'static str {
        match self {
            Self::Records => "records",
            Self::Headers => "headers",
            Self::Archive => "headers/archive",
            Self::Manifests => "manifests",
        }
    }
}

/// The folder of a vault on disk. Call `ensure` once before the first write.
#[derive(Debug, Clone)]
pub struct FolderLayout {
    root: PathBuf,
}

impl FolderLayout {
    /// A layout rooted at `root`. Nothing is created until `ensure`.
    #[must_use]
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    /// The root folder of the vault.
    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Creates the four folders when they are missing. Existing folders and the files in them are left alone.
    ///
    /// # Errors
    ///
    /// Returns `Unavailable` when a folder cannot be created.
    pub fn ensure(&self) -> Result<(), SyncError> {
        for subdir in [
            Subdir::Records,
            Subdir::Headers,
            Subdir::Archive,
            Subdir::Manifests,
        ] {
            fs::create_dir_all(self.path(subdir)).map_err(|_| SyncError::Unavailable)?;
        }
        Ok(())
    }

    /// Creates `name` in `subdir` with `bytes`, unless that name already exists. An existing file is never replaced.
    ///
    /// # Errors
    ///
    /// Returns `Unavailable` when the folder is missing or the write fails. The folder is left as it was.
    pub fn create_new(
        &self,
        subdir: Subdir,
        name: &str,
        bytes: &[u8],
    ) -> Result<Created, SyncError> {
        create::create_new(&self.path(subdir), name, bytes)
    }

    /// The bytes of `name` in `subdir`, or `None` when that file does not exist.
    ///
    /// # Errors
    ///
    /// Returns `Unavailable` when the folder itself is missing, which is not the same as a missing file, or when the read
    /// fails. A missing folder is never reported as an absent file.
    pub fn read(&self, subdir: Subdir, name: &str) -> Result<Option<Vec<u8>>, SyncError> {
        match fs::read(self.path(subdir).join(name)) {
            Ok(bytes) => Ok(Some(bytes)),
            Err(error) if error.kind() == ErrorKind::NotFound && self.path(subdir).is_dir() => {
                Ok(None)
            }
            Err(_) => Err(SyncError::Unavailable),
        }
    }

    /// The names of the regular files in `subdir`, sorted. Folders and symbolic links are skipped.
    ///
    /// # Errors
    ///
    /// Returns `Unavailable` when the folder cannot be read. An unreadable folder is never an empty list.
    pub fn list(&self, subdir: Subdir) -> Result<Vec<String>, SyncError> {
        let entries = fs::read_dir(self.path(subdir)).map_err(|_| SyncError::Unavailable)?;
        let mut names = Vec::new();
        for entry in entries {
            let entry = entry.map_err(|_| SyncError::Unavailable)?;
            let file_type = entry.file_type().map_err(|_| SyncError::Unavailable)?;
            if !file_type.is_file() {
                continue;
            }
            if let Some(name) = entry.file_name().to_str() {
                names.push(name.to_owned());
            }
        }
        names.sort();
        Ok(names)
    }

    fn path(&self, subdir: Subdir) -> PathBuf {
        self.root.join(subdir.relative())
    }
}
