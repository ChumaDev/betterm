//! Tests of the record operations of the folder backend (ADR 0007, accept rule; ADR 0011, D4). Each test works in its own
//! folder under the system temporary directory and removes it when the test ends. The async operations run on a small
//! executor written here with std only, because betterm-sync has no dev dependencies (ADR 0001).
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::collections::BTreeMap;
use std::future::Future;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use betterm_sync::{
    FileBackend, HeaderId, PutOutcome, RecordId, SyncBackend, SyncError, WriterId, record_file_name,
};

/// Runs a future to completion on a current-thread runtime. The folder operations run on the blocking pool, so they
/// need a runtime, as the core's do.
fn block_on<F: Future>(future: F) -> F::Output {
    tokio::runtime::Builder::new_current_thread()
        .build()
        .expect("a runtime for the test")
        .block_on(future)
}

/// A folder that is removed when the test ends.
struct Scratch(PathBuf);

impl Scratch {
    fn new(label: &str) -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_nanos());
        let path = std::env::temp_dir().join(format!(
            "betterm-sync-backend-{label}-{}-{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&path).expect("create the scratch folder");
        Self(path)
    }

    fn backend(&self) -> FileBackend {
        // The folder itself must exist: the backend creates its subfolders, never the folder.
        std::fs::create_dir_all(self.0.join("vault")).expect("the folder");
        FileBackend::new(self.0.join("vault"), WriterId::from_bytes([0x31; 16]))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A seeded xorshift generator, so the property-style test repeats the same cases on every run.
struct Rng(u64);

impl Rng {
    fn next_u64(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
}

fn record(byte: u8) -> RecordId {
    RecordId([byte; 16])
}

#[test]
fn a_new_record_is_created_an_identical_repeat_succeeds_and_a_different_one_is_refused() {
    let scratch = Scratch::new("accept");
    let backend = scratch.backend();
    let id = record(4);

    assert_eq!(
        block_on(backend.put_record(id, b"first")),
        Ok(PutOutcome::Created)
    );
    assert_eq!(
        block_on(backend.put_record(id, b"first")),
        Ok(PutOutcome::Identical)
    );
    assert_eq!(
        block_on(backend.put_record(id, b"second")),
        Err(SyncError::Integrity)
    );
    // The refused write overwrote nothing.
    assert_eq!(
        block_on(backend.get_record(id)),
        Ok(Some(b"first".to_vec()))
    );
}

#[test]
fn a_record_that_was_never_stored_is_none() {
    let scratch = Scratch::new("absent");
    assert_eq!(block_on(scratch.backend().get_record(record(9))), Ok(None));
}

#[test]
fn a_listing_gives_the_stored_ids_in_name_order_with_no_cursor() {
    let scratch = Scratch::new("list");
    let backend = scratch.backend();
    for byte in [7u8, 2, 5] {
        block_on(backend.put_record(record(byte), &[byte])).expect("put");
    }

    let page = block_on(backend.list_records(None)).expect("list");
    assert_eq!(page.records, vec![record(2), record(5), record(7)]);
    assert_eq!(page.next_cursor, None);
}

#[test]
fn a_folder_with_nothing_written_yet_lists_empty_and_a_missing_folder_is_unavailable() {
    let scratch = Scratch::new("empty-listing");
    let root = scratch.0.join("vault");
    // The folder exists, and nothing has been written to it.
    std::fs::create_dir_all(&root).expect("the folder");
    let backend = FileBackend::new(&root, WriterId::from_bytes([0x31; 16]));
    assert_eq!(
        block_on(backend.list_records(None)).map(|page| page.records),
        Ok(Vec::new())
    );
    assert_eq!(block_on(backend.list_headers()), Ok(Vec::new()));
    // A folder that is not there, such as one on a share that is not mounted, is never an empty listing.
    let missing = FileBackend::new(scratch.0.join("absent"), WriterId::from_bytes([0x31; 16]));
    assert_eq!(
        block_on(missing.list_records(None)).err(),
        Some(SyncError::Unavailable)
    );
    assert!(!scratch.0.join("absent").exists(), "a read creates nothing");
}

#[test]
fn the_folder_backend_never_asks_for_conditional_writes() {
    let scratch = Scratch::new("caps");
    assert!(!scratch.backend().capabilities().conditional_writes);
}

#[test]
fn a_random_sequence_of_puts_follows_the_accept_rule_and_never_changes_a_stored_record() {
    let scratch = Scratch::new("property");
    let backend = scratch.backend();
    let mut model: BTreeMap<[u8; 16], Vec<u8>> = BTreeMap::new();
    let mut rng = Rng(0x9e37_79b9_7f4a_7c15);

    for _ in 0..600 {
        let id = (rng.next_u64() % 12) as u8;
        let body = vec![(rng.next_u64() % 3) as u8; 1 + (rng.next_u64() % 4) as usize];
        let result = block_on(backend.put_record(record(id), &body));
        match model.get(&[id; 16]) {
            None => {
                assert_eq!(result, Ok(PutOutcome::Created));
                model.insert([id; 16], body);
            }
            Some(stored) if *stored == body => assert_eq!(result, Ok(PutOutcome::Identical)),
            Some(_) => assert_eq!(result, Err(SyncError::Integrity)),
        }
    }

    // Every stored record reads back as the model holds it, and the listing is the set of stored ids.
    for (id, stored) in &model {
        assert_eq!(
            block_on(backend.get_record(RecordId(*id))),
            Ok(Some(stored.clone()))
        );
    }
    let listed: Vec<RecordId> = block_on(backend.list_records(None)).expect("list").records;
    let expected: Vec<RecordId> = model.keys().map(|id| RecordId(*id)).collect();
    assert_eq!(listed, expected);
    // The file name is the record id as 32 hex digits, so a name is never a path.
    assert_eq!(record_file_name(record(0)).len(), 32);
}

#[test]
fn a_header_is_stored_once_read_back_and_listed_by_its_id() {
    // ADR 0011, D4: the backend stores the vault's bytes. The accept rule is the record rule: a header file is never
    // replaced, an identical repeat succeeds, and a different repeat is an integrity error.
    let scratch = Scratch::new("header");
    let backend = scratch.backend();
    let id = HeaderId([7; 16]);
    assert_eq!(
        block_on(backend.put_header(id, b"header bytes", 0)),
        Ok(PutOutcome::Created)
    );
    assert_eq!(
        block_on(backend.put_header(id, b"header bytes", 0)),
        Ok(PutOutcome::Identical)
    );
    assert_eq!(
        block_on(backend.put_header(id, b"other bytes", 0)),
        Err(SyncError::Integrity)
    );
    assert_eq!(
        block_on(backend.get_header(id)),
        Ok(Some(b"header bytes".to_vec()))
    );
    assert_eq!(block_on(backend.get_header(HeaderId([8; 16]))), Ok(None));
    assert_eq!(block_on(backend.list_headers()), Ok(vec![id]));
}

#[test]
fn a_manifest_is_stored_once_and_a_different_one_under_the_same_sequence_is_refused() {
    let scratch = Scratch::new("manifest");
    let backend = scratch.backend();
    assert_eq!(
        block_on(backend.put_manifest(1, b"one", 0)),
        Ok(PutOutcome::Created)
    );
    assert_eq!(
        block_on(backend.put_manifest(1, b"one", 0)),
        Ok(PutOutcome::Identical)
    );
    assert_eq!(
        block_on(backend.put_manifest(1, b"two", 0)),
        Err(SyncError::Integrity)
    );
    assert_eq!(block_on(backend.get_manifests()), Ok(vec![b"one".to_vec()]));
}

#[test]
fn every_device_manifest_is_listed_and_a_name_that_is_not_a_manifest_is_ignored() {
    let scratch = Scratch::new("manifests-two");
    let root = scratch.0.join("vault");
    std::fs::create_dir_all(&root).expect("the folder");
    let first = FileBackend::new(&root, WriterId::from_bytes([1; 16]));
    let second = FileBackend::new(&root, WriterId::from_bytes([2; 16]));
    block_on(first.put_manifest(1, b"a", 0)).expect("the first device writes");
    block_on(second.put_manifest(1, b"b", 0)).expect("the second device writes the same sequence");
    std::fs::write(root.join("manifests").join("notes.txt"), b"x").expect("a foreign file");

    let mut listed = block_on(first.get_manifests()).expect("list");
    listed.sort();
    assert_eq!(listed, vec![b"a".to_vec(), b"b".to_vec()]);
}
