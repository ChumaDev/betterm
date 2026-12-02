//! The no-replace create where the hard link fails (see `write_linked`).

#![allow(clippy::expect_used)]

use std::fs::{self, File};
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use super::{Created, write_linked};
use crate::SyncError;

/// A folder that is removed when the test ends.
struct Scratch(PathBuf);

impl Scratch {
    fn new(label: &str) -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_nanos());
        let path = std::env::temp_dir().join(format!(
            "betterm-sync-create-{label}-{}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&path).expect("create the scratch folder");
        Self(path)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Writes `bytes` to `dir/name` with the given link, as the create does, and leaves no temporary file behind.
fn create_with(
    dir: &Path,
    name: &str,
    bytes: &[u8],
    link: impl Fn(&Path, &Path) -> io::Result<()>,
) -> Result<Created, SyncError> {
    let temp = dir.join(".tmp-test");
    let mut file = File::create_new(&temp).expect("the temporary file");
    let outcome = write_linked(&mut file, &temp, dir, name, bytes, link);
    drop(file);
    let _ = fs::remove_file(&temp);
    outcome
}

#[test]
fn a_file_system_without_hard_links_gives_the_name_by_rename() {
    let folder = Scratch::new("no-links");
    let outcome = create_with(&folder.0, "record", b"bytes", |_, _| {
        Err(io::Error::from(ErrorKind::Unsupported))
    });
    assert_eq!(outcome.expect("created"), Created::New);
    assert_eq!(fs::read(folder.0.join("record")).expect("read"), b"bytes");
    assert!(
        !folder.0.join(".tmp-test").exists(),
        "the temporary name is gone"
    );
}

#[test]
fn a_taken_name_is_left_alone_when_the_link_fails_for_another_reason() {
    let folder = Scratch::new("taken");
    fs::write(folder.0.join("record"), b"first").expect("the taken name");
    let outcome = create_with(&folder.0, "record", b"second", |_, _| {
        Err(io::Error::from(ErrorKind::Unsupported))
    });
    assert_eq!(outcome.expect("reported"), Created::Existing);
    assert_eq!(
        fs::read(folder.0.join("record")).expect("read"),
        b"first",
        "the file under the name is not replaced"
    );
}

#[test]
fn a_link_that_reports_an_existing_name_is_existing() {
    let folder = Scratch::new("exists");
    let outcome = create_with(&folder.0, "record", b"second", |_, _| {
        Err(io::Error::from(ErrorKind::AlreadyExists))
    });
    assert_eq!(outcome.expect("reported"), Created::Existing);
    assert!(
        !folder.0.join("record").exists(),
        "nothing was written under the name"
    );
}
