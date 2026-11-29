//! The folder layout (ADR 0007, Folder layout): the four folders of a folder vault and the no-replace creates in them.
//! Every file name is built here from a typed value (a record id, a writer id, or a number) through the functions in
//! `names`. A caller never passes a name, so no call can reach a path outside its folder. The reads and the listing are
//! in `reads`.

use std::fs;
use std::path::{Path, PathBuf};

use super::create::{self, Created};
use super::names::{self, WriterId};
use crate::{RecordId, SyncError};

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
#[derive(Clone)]
pub struct FolderLayout {
    root: PathBuf,
}

impl std::fmt::Debug for FolderLayout {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // The root is a user folder, often inside a cloud-sync folder, so it is not printed.
        f.debug_struct("FolderLayout").finish_non_exhaustive()
    }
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

    /// Creates the record file for `id` with `bytes`, unless it exists. An existing file is never replaced.
    ///
    /// # Errors
    ///
    /// Returns `Unavailable` when the folder is missing or the write fails. See `create` for the state after a failure.
    pub fn create_record(&self, id: RecordId, bytes: &[u8]) -> Result<Created, SyncError> {
        self.create(Subdir::Records, &names::record_file_name(id), bytes)
    }

    /// Creates the header file for `revision` and `writer` with `bytes`, unless it exists.
    ///
    /// # Errors
    ///
    /// Returns `Unavailable` when the folder is missing or the write fails.
    pub fn create_header(
        &self,
        revision: u64,
        writer: WriterId,
        bytes: &[u8],
    ) -> Result<Created, SyncError> {
        self.create(
            Subdir::Headers,
            &names::header_file_name(revision, writer),
            bytes,
        )
    }

    /// Creates the manifest file for `sequence` and `writer` with `bytes`, unless it exists.
    ///
    /// # Errors
    ///
    /// Returns `Unavailable` when the folder is missing or the write fails.
    pub fn create_manifest(
        &self,
        sequence: u64,
        writer: WriterId,
        bytes: &[u8],
    ) -> Result<Created, SyncError> {
        self.create(
            Subdir::Manifests,
            &names::manifest_file_name(sequence, writer),
            bytes,
        )
    }

    fn create(&self, subdir: Subdir, name: &str, bytes: &[u8]) -> Result<Created, SyncError> {
        create::create_new(&self.path(subdir), name, bytes)
    }

    /// The folder of `subdir` under the root. Visible to the reads in the sibling module.
    pub(super) fn path(&self, subdir: Subdir) -> PathBuf {
        self.root.join(subdir.relative())
    }
}
