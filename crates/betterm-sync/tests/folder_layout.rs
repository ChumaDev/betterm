//! Tests of the folder layout (ADR 0007, Folder layout): the folders, the no-replace create, the reads and the listings,
//! and the file-name grammar. Each test works in its own folder under the system temporary directory and removes it when
//! the test ends. The helpers use std only, because betterm-sync has no dev dependencies (ADR 0001).
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use betterm_sync::{
    Created, FolderLayout, HeaderId, RecordId, Subdir, SyncError, WriterId, header_file_name,
    manifest_file_name, parse_header_file_name, parse_manifest_file_name, parse_record_file_name,
    record_file_name,
};

/// A folder that is removed when the test ends.
struct Scratch(PathBuf);

impl Scratch {
    fn new(label: &str) -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_nanos());
        let path = std::env::temp_dir().join(format!(
            "betterm-sync-{label}-{}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&path).expect("create the scratch folder");
        Self(path)
    }

    /// A layout whose folder exists. The tests create its four subfolders with `ensure`, as a write does.
    fn layout(&self) -> FolderLayout {
        let root = self.0.join("vault");
        fs::create_dir_all(&root).expect("the folder");
        FolderLayout::new(root)
    }

    fn vault(&self) -> &Path {
        &self.0
    }

    fn records(&self) -> PathBuf {
        self.0.join("vault/records")
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// A seeded xorshift generator, so the property-style tests repeat the same cases on every run.
struct Rng(u64);

impl Rng {
    fn next_u64(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn bytes16(&mut self) -> [u8; 16] {
        let mut out = [0u8; 16];
        out[..8].copy_from_slice(&self.next_u64().to_le_bytes());
        out[8..].copy_from_slice(&self.next_u64().to_le_bytes());
        out
    }
}

const WRITER_HEX: &str = "00112233445566778899aabbccddeeff";

fn record(byte: u8) -> RecordId {
    RecordId([byte; 16])
}

fn writer() -> WriterId {
    let mut bytes = [0u8; 16];
    for (index, slot) in bytes.iter_mut().enumerate() {
        let high = u8::try_from(index).expect("index fits in a byte");
        *slot = high.wrapping_mul(17);
    }
    WriterId::from_bytes(bytes)
}

fn writer_bytes() -> [u8; 16] {
    *writer().as_bytes()
}

#[test]
fn ensure_creates_the_four_folders_and_keeps_what_is_already_there() {
    let scratch = Scratch::new("ensure");
    let layout = scratch.layout();
    layout.ensure().expect("create the folders");
    for folder in ["records", "headers", "headers/archive", "manifests"] {
        assert!(
            scratch.vault().join("vault").join(folder).is_dir(),
            "{folder} exists"
        );
    }
    fs::write(scratch.vault().join("vault/manifests/kept"), b"kept").expect("write a file");
    layout.ensure().expect("a second call succeeds");
    assert_eq!(
        fs::read(scratch.vault().join("vault/manifests/kept")).expect("read"),
        b"kept"
    );
}

#[test]
fn a_free_record_is_created_and_a_taken_one_is_left_alone() {
    let scratch = Scratch::new("create");
    let layout = scratch.layout();
    layout.ensure().expect("create the folders");

    assert_eq!(
        layout.create_record(record(7), b"first").expect("create"),
        Created::New
    );
    assert_eq!(
        layout
            .create_record(record(7), b"second")
            .expect("second create"),
        Created::Existing
    );
    assert_eq!(
        layout.read_record(record(7)).expect("read"),
        Some(b"first".to_vec())
    );
    // The temporary name of the second write is gone, so only the record is listed.
    assert_eq!(
        layout.list(Subdir::Records).expect("list"),
        vec![record_file_name(record(7))]
    );
}

#[test]
fn headers_and_manifests_are_created_and_read_by_id_and_writer() {
    let scratch = Scratch::new("headers");
    let layout = scratch.layout();
    layout.ensure().expect("create the folders");
    let writer = writer();

    let id5 = HeaderId([5; 16]);
    let id6 = HeaderId([6; 16]);
    assert_eq!(
        layout.create_header(id5, b"h5").expect("header"),
        Created::New
    );
    assert_eq!(
        layout.read_header(id5).expect("read header"),
        Some(b"h5".to_vec())
    );
    assert_eq!(layout.read_header(id6).expect("missing header"), None);
    assert_eq!(
        layout.create_manifest(9, writer, b"m9").expect("manifest"),
        Created::New
    );
    assert_eq!(
        layout.read_manifest(9, writer).expect("read manifest"),
        Some(b"m9".to_vec())
    );
    assert_eq!(
        layout.list(Subdir::Headers).expect("list headers"),
        vec![header_file_name(id5)]
    );
    assert_eq!(
        layout.list(Subdir::Manifests).expect("list manifests"),
        vec![manifest_file_name(9, writer)]
    );
}

#[cfg(unix)]
#[test]
fn a_created_file_is_readable_only_by_its_owner() {
    use std::os::unix::fs::PermissionsExt;

    let scratch = Scratch::new("mode");
    let layout = scratch.layout();
    layout.ensure().expect("create the folders");
    layout.create_record(record(9), b"bytes").expect("create");
    let path = scratch.records().join(record_file_name(record(9)));
    let mode = fs::metadata(path).expect("metadata").permissions().mode() & 0o777;
    assert_eq!(mode, 0o600);
}

#[test]
fn a_missing_folder_is_unavailable_and_never_an_absent_file_or_an_empty_list() {
    let scratch = Scratch::new("missing");
    // The folder itself is not there, as on a share that is not mounted. Nothing is created, and nothing reads as empty.
    let layout = FolderLayout::new(scratch.vault().join("absent"));
    assert_eq!(layout.read_record(record(1)), Err(SyncError::Unavailable));
    assert_eq!(layout.list(Subdir::Records), Err(SyncError::Unavailable));
    assert_eq!(
        layout.create_record(record(1), b"x"),
        Err(SyncError::Unavailable)
    );
    assert!(
        !scratch.vault().join("absent").exists(),
        "nothing is created"
    );
}

#[test]
fn a_record_that_is_not_there_in_an_existing_folder_is_none() {
    let scratch = Scratch::new("absent");
    let layout = scratch.layout();
    layout.ensure().expect("create the folders");
    assert_eq!(layout.read_record(record(1)).expect("read"), None);
}

#[test]
fn a_listing_is_sorted_by_name_and_skips_folders_and_temporary_names() {
    let scratch = Scratch::new("listing");
    let layout = scratch.layout();
    layout.ensure().expect("create the folders");
    for byte in [3u8, 1, 2] {
        layout.create_record(record(byte), b"x").expect("create");
    }
    fs::create_dir(scratch.records().join("folder")).expect("create a folder");
    fs::write(scratch.records().join(".tmp-1-2-3"), b"partial").expect("write a temporary name");

    assert_eq!(
        layout.list(Subdir::Records).expect("list"),
        vec![
            record_file_name(record(1)),
            record_file_name(record(2)),
            record_file_name(record(3))
        ]
    );
}

#[cfg(unix)]
#[test]
fn a_symbolic_link_is_neither_listed_nor_read_as_a_record() {
    let scratch = Scratch::new("link");
    let layout = scratch.layout();
    layout.ensure().expect("create the folders");
    layout.create_record(record(1), b"target").expect("create");
    let target = scratch.records().join(record_file_name(record(1)));
    std::os::unix::fs::symlink(&target, scratch.records().join(record_file_name(record(2))))
        .expect("symlink");

    assert_eq!(
        layout.list(Subdir::Records).expect("list"),
        vec![record_file_name(record(1))]
    );
    assert_eq!(layout.read_record(record(2)), Err(SyncError::Unavailable));
}

#[test]
fn record_names_round_trip_for_seeded_random_ids() {
    let mut rng = Rng(0x9e37_79b9_7f4a_7c15);
    for _ in 0..2_000 {
        let id = RecordId(rng.bytes16());
        let name = record_file_name(id);
        assert_eq!(name.len(), 32);
        assert!(
            name.bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        );
        assert_eq!(parse_record_file_name(&name), Some(id));
    }
}

#[test]
fn header_and_manifest_names_round_trip_for_seeded_random_values() {
    let mut rng = Rng(0x2545_f491_4f6c_dd1d);
    for _ in 0..2_000 {
        let number = rng.next_u64();
        let writer = WriterId::from_bytes(rng.bytes16());
        let header_id = HeaderId(rng.bytes16());
        assert_eq!(
            parse_header_file_name(&header_file_name(header_id)),
            Some(header_id)
        );
        let manifest = manifest_file_name(number, writer);
        assert_eq!(parse_manifest_file_name(&manifest), Some((number, writer)));
    }
}

#[test]
fn names_that_are_not_canonical_do_not_parse() {
    let upper = WRITER_HEX.to_ascii_uppercase();
    assert_eq!(parse_record_file_name(&upper), None, "uppercase hex");
    assert_eq!(parse_record_file_name(&WRITER_HEX[..31]), None, "31 digits");
    assert_eq!(
        parse_record_file_name(".tmp-1-2-3"),
        None,
        "a temporary name"
    );

    assert_eq!(
        parse_header_file_name(&format!("header-{WRITER_HEX}")),
        Some(HeaderId(writer_bytes())),
        "a canonical header name"
    );
    assert_eq!(
        parse_header_file_name(&format!("header-{}", WRITER_HEX.to_ascii_uppercase())),
        None,
        "uppercase hex"
    );
    assert_eq!(
        parse_header_file_name(&format!("header-{}", &WRITER_HEX[..31])),
        None,
        "31 digits"
    );
    assert_eq!(
        parse_header_file_name(&format!("header-{WRITER_HEX}0")),
        None,
        "33 digits"
    );
    assert_eq!(
        parse_header_file_name(&format!("header-1-{WRITER_HEX}")),
        None,
        "the old revision-and-writer shape"
    );
    assert_eq!(
        parse_header_file_name(&format!("manifest-{WRITER_HEX}")),
        None,
        "the wrong prefix"
    );
    assert_eq!(parse_header_file_name("../header-x"), None, "a path");
    assert_eq!(
        parse_header_file_name(".tmp-header-x"),
        None,
        "a temporary name"
    );

    assert_eq!(
        parse_manifest_file_name(&format!("manifest-0-{WRITER_HEX}")),
        Some((0, writer()))
    );
    assert_eq!(
        parse_manifest_file_name(&format!("manifest-00-{WRITER_HEX}")),
        None,
        "a leading zero"
    );
    assert_eq!(
        parse_manifest_file_name(&format!("header-0-{WRITER_HEX}")),
        None,
        "the wrong prefix"
    );
}

#[test]
fn writer_ids_compare_their_most_significant_byte_first() {
    let mut high = [0u8; 16];
    high[0] = 1;
    let mut low = [0u8; 16];
    low[15] = 255;
    assert!(WriterId::from_bytes(high) > WriterId::from_bytes(low));
    assert_eq!(WriterId::from_bytes(low).as_bytes(), &low);
}
