//! The entry and kind types of a folder listing, as the SFTP contract serializes them.

use core::fmt;

use betterm_sftp::{EntryKind, SftpEntry};
use serde::Serialize;

/// What a listed entry is, as the contract's `kind`. It serializes as `"dir"`, `"file"`, `"link"` or `"other"`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SftpKind {
    /// A folder.
    Dir,
    /// A regular file.
    File,
    /// A symbolic link.
    Link,
    /// Anything else.
    Other,
}

impl From<EntryKind> for SftpKind {
    fn from(kind: EntryKind) -> Self {
        match kind {
            EntryKind::Dir => Self::Dir,
            EntryKind::File => Self::File,
            EntryKind::Link => Self::Link,
            EntryKind::Other => Self::Other,
        }
    }
}

/// One entry of a folder listing, as the contract's `SftpEntry`. It serializes with camelCase keys.
#[derive(Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SftpEntryView {
    /// The file name, without its folder.
    pub name: String,
    /// The path on the server.
    pub path: String,
    /// What the entry is.
    pub kind: SftpKind,
    /// The size in bytes, when the server reports it.
    pub size: Option<u64>,
    /// The modification time in milliseconds since the Unix epoch, when the server reports it.
    pub modified_ms: Option<u64>,
}

impl fmt::Debug for SftpEntryView {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Names and paths are not printed, so a debug view shows no file name.
        f.debug_struct("SftpEntryView")
            .field("kind", &self.kind)
            .finish_non_exhaustive()
    }
}

impl From<&SftpEntry> for SftpEntryView {
    fn from(entry: &SftpEntry) -> Self {
        Self {
            name: entry.name.clone(),
            path: entry.path.clone(),
            kind: SftpKind::from(entry.kind),
            size: entry.size,
            modified_ms: entry.modified_ms,
        }
    }
}
