use russh_sftp::protocol::FileType;

/// What a listed entry is. A symbolic link is reported as `Link`, not as the file it points to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryKind {
    /// A folder.
    Dir,
    /// A regular file.
    File,
    /// A symbolic link.
    Link,
    /// Anything else, such as a device or a socket.
    Other,
}

/// One entry of a folder listing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SftpEntry {
    /// The file name, without its folder.
    pub name: String,
    /// The path on the server, built from the listed folder and the name.
    pub path: String,
    /// What the entry is.
    pub kind: EntryKind,
    /// The size in bytes, when the server reports it.
    pub size: Option<u64>,
    /// The modification time in milliseconds since the Unix epoch, when the server reports it.
    pub modified_ms: Option<u64>,
}

/// Maps the file type that the server reports to an entry kind.
pub(crate) fn kind_of(file_type: FileType) -> EntryKind {
    match file_type {
        FileType::Dir => EntryKind::Dir,
        FileType::File => EntryKind::File,
        FileType::Symlink => EntryKind::Link,
        FileType::Other => EntryKind::Other,
    }
}

/// Converts the modification time of the protocol, which counts whole seconds, to milliseconds.
pub(crate) fn modified_ms(mtime: Option<u32>) -> Option<u64> {
    mtime.map(|seconds| u64::from(seconds) * 1000)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_file_type_maps_to_its_kind() {
        assert_eq!(kind_of(FileType::Dir), EntryKind::Dir);
        assert_eq!(kind_of(FileType::File), EntryKind::File);
        assert_eq!(kind_of(FileType::Symlink), EntryKind::Link);
        assert_eq!(kind_of(FileType::Other), EntryKind::Other);
    }

    #[test]
    fn modification_time_is_converted_to_milliseconds() {
        assert_eq!(modified_ms(Some(1)), Some(1_000));
        assert_eq!(modified_ms(None), None);
        assert_eq!(modified_ms(Some(u32::MAX)), Some(4_294_967_295_000));
    }
}
