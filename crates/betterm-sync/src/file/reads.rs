//! The reads and the listing of the folder layout. A missing folder is `Unavailable`, never an absent file or an empty
//! list, so a caller cannot mistake a missing folder for a missing record.

use std::fs;
use std::io;

use super::create::TEMP_PREFIX;
use super::layout::{FolderLayout, Subdir};
use super::names::{self, WriterId};
use crate::{HeaderId, RecordId, SyncError};

impl FolderLayout {
    /// The bytes of the record `id`, or `None` when that record does not exist.
    ///
    /// # Errors
    ///
    /// Returns `Unavailable` when the folder is missing, which is not the same as an absent record, or when the read
    /// fails. A symbolic link or a folder under the record's name is `Unavailable` too.
    pub fn read_record(&self, id: RecordId) -> Result<Option<Vec<u8>>, SyncError> {
        self.read(Subdir::Records, &names::record_file_name(id))
    }

    /// The bytes of the header `header_id`, or `None` when that file does not exist.
    ///
    /// # Errors
    ///
    /// Returns `Unavailable` as `read_record` does.
    pub fn read_header(&self, header_id: HeaderId) -> Result<Option<Vec<u8>>, SyncError> {
        self.read(Subdir::Headers, &names::header_file_name(header_id))
    }

    /// The bytes of the manifest for `sequence` and `writer`, or `None` when that file does not exist.
    ///
    /// # Errors
    ///
    /// Returns `Unavailable` as `read_record` does.
    pub fn read_manifest(
        &self,
        sequence: u64,
        writer: WriterId,
    ) -> Result<Option<Vec<u8>>, SyncError> {
        self.read(
            Subdir::Manifests,
            &names::manifest_file_name(sequence, writer),
        )
    }

    /// The names of the regular files in `subdir`, sorted by name as text. That is not revision order: revision 10 sorts
    /// before revision 9. Folders, symbolic links, names that are not UTF-8, and temporary names are skipped.
    ///
    /// # Errors
    ///
    /// Returns `Unavailable` when the folder cannot be read. An unreadable folder is never an empty list.
    pub fn list(&self, subdir: Subdir) -> Result<Vec<String>, SyncError> {
        // A subfolder that nothing has written to yet is empty. The folder itself is checked by `require_root`.
        let entries = match fs::read_dir(self.path(subdir)) {
            Ok(entries) => entries,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound && self.root().is_dir() => {
                return Ok(Vec::new());
            }
            Err(_) => return Err(SyncError::Unavailable),
        };
        let mut names = Vec::new();
        for entry in entries {
            let entry = entry.map_err(|_| SyncError::Unavailable)?;
            // DirEntry::file_type does not follow links, so a link is not a regular file here.
            let is_file = entry
                .file_type()
                .map_err(|_| SyncError::Unavailable)?
                .is_file();
            let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
                continue;
            };
            if is_file && !name.starts_with(TEMP_PREFIX) {
                names.push(name);
            }
        }
        names.sort();
        Ok(names)
    }

    /// Reads `name` in `subdir`. A link or a folder under that name is not a file, so it is `Unavailable`.
    fn read(&self, subdir: Subdir, name: &str) -> Result<Option<Vec<u8>>, SyncError> {
        let path = self.path(subdir).join(name);
        match fs::symlink_metadata(&path) {
            Ok(metadata) if metadata.is_file() => fs::read(&path)
                .map(Some)
                .map_err(|_| SyncError::Unavailable),
            Ok(_) => Err(SyncError::Unavailable),
            // A file that is not there is absent when the folder is there. A subfolder nothing has written to is missing too.
            Err(error) if error.kind() == io::ErrorKind::NotFound && self.root().is_dir() => {
                Ok(None)
            }
            Err(_) => Err(SyncError::Unavailable),
        }
    }
}
