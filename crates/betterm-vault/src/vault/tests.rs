//! Tests for the local vault. Every unlock runs Argon2id at the production floor (64 MiB, t = 3, p = 1),
//! so the number of unlocks is kept small. Tests that only need the record layer use the Vault Key that
//! one unlock already produced.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use betterm_crypto::constants::{
    ARGON2ID_CEILING_ITERATIONS, ARGON2ID_CEILING_MEMORY_KIB, ARGON2ID_CEILING_PARALLELISM,
    ARGON2ID_FLOOR_ITERATIONS, ARGON2ID_FLOOR_MEMORY_KIB, ARGON2ID_FLOOR_PARALLELISM,
};
use betterm_crypto::{
    KdfParams, VaultKey, decode_recovery_key, derive_folder_wrap_key, encode_recovery_key,
    generate_recovery_key,
};
use betterm_secret::{SecretBytes, SecretString};
use betterm_sync::{RecordEnvelope, RecordId};

use super::*;
use crate::{
    Body, Group, Host, HostAuth, Item, ItemId, ItemType, KnownHost, Payload, SshKey, VaultError,
};

pub(super) const PASSWORD: &str = "correct horse battery staple";
const SECRET_PASSWORD: &str = "hunter2-correct-horse-0451";
const HOSTNAME_NEEDLE: &str = "h7.example.test";
/// A PEM body with a distinctive run of bytes, so a plaintext copy in the file is easy to find.
const PEM_NEEDLE: &str = "-----BEGIN OPENSSH PRIVATE KEY-----\nkey-body-needle-9c1e\n-----END OPENSSH PRIVATE KEY-----\n";
const PASSPHRASE_NEEDLE: &str = "passphrase-needle-4d2b";
const GROUP_NAME_NEEDLE: &str = "group-name-needle-7a3f";

/// The production floor for Argon2id (ADR 0009).
pub(super) fn floor() -> KdfParams {
    KdfParams {
        memory_kib: ARGON2ID_FLOOR_MEMORY_KIB,
        iterations: ARGON2ID_FLOOR_ITERATIONS,
        parallelism: ARGON2ID_FLOOR_PARALLELISM,
    }
}

pub(super) fn secret(text: &str) -> SecretString {
    SecretString::new(text.to_owned())
}

fn copy_key(key: &VaultKey) -> VaultKey {
    VaultKey::from_bytes(*key.expose_bytes())
}

static NEXT_DIR: AtomicUsize = AtomicUsize::new(0);

/// A scratch directory, removed when the test ends.
pub(super) struct TestDir(PathBuf);

impl TestDir {
    pub(super) fn new(name: &str) -> Self {
        let n = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "betterm-vault-test-{}-{n}-{name}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create the test directory");
        Self(dir)
    }

    pub(super) fn vault_path(&self) -> PathBuf {
        self.0.join("vault.bmv")
    }

    pub(super) fn other_path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// SplitMix64. Test inputs only: it is never a source of keys, salts or ids in the vault itself.
struct Rng(u64);

impl Rng {
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// A value in `0..bound`.
    fn below(&mut self, bound: usize) -> usize {
        let value = self.next_u64() % u64::try_from(bound).expect("bound fits in u64");
        usize::try_from(value).expect("value below bound fits in usize")
    }

    fn bytes<const N: usize>(&mut self) -> [u8; N] {
        let mut out = [0u8; N];
        for chunk in out.chunks_mut(8) {
            let bytes = self.next_u64().to_le_bytes();
            chunk.copy_from_slice(&bytes[..chunk.len()]);
        }
        out
    }

    /// Text of up to `max_len` characters, including non-ASCII characters so that UTF-8 is exercised.
    fn text(&mut self, max_len: usize) -> String {
        const ALPHABET: &[char] = &[
            'a', 'b', 'c', 'd', 'e', 'f', 'g', 'h', '0', '1', '2', '-', '_', ' ', 'é', 'ß', 'Ж',
            '✓',
        ];
        let len = self.below(max_len + 1);
        (0..len)
            .map(|_| ALPHABET[self.below(ALPHABET.len())])
            .collect()
    }
}

fn host_with(seed: u8, port: u16) -> Host {
    Host {
        id: ItemId([seed; 16]),
        name: format!("host {seed}"),
        group: None,
        hostname: format!("h{seed}.example.test"),
        port,
        username: Some("deploy".to_owned()),
        tags: vec!["ci".to_owned()],
        auth: HostAuth::Password(secret(&format!("pw-{seed}"))),
    }
}

fn known_with(seed: u8) -> KnownHost {
    KnownHost {
        id: ItemId([seed; 16]),
        hostname: format!("k{seed}.example.test"),
        port: 22,
        algorithm: "ssh-ed25519".to_owned(),
        public_key: vec![0, 0, 0, 11, seed, 2, 3],
        fingerprint: format!("SHA256:{seed}"),
        first_seen: 1_700_000_000,
        last_verified: -1,
        replaced_at: None,
    }
}

/// An SSH key record with a seed-dependent PEM body.
fn ssh_key_with(seed: u8, passphrase: Option<&str>) -> SshKey {
    SshKey {
        id: ItemId([seed; 16]),
        name: format!("key {seed}"),
        pem: SecretBytes::new(format!("{PEM_NEEDLE}{seed}").into_bytes()),
        passphrase: passphrase.map(secret),
    }
}

fn random_host(rng: &mut Rng, id: [u8; 16]) -> Host {
    let auth = match rng.below(4) {
        0 => HostAuth::Prompt,
        1 => HostAuth::Agent,
        2 => HostAuth::Key(ItemId(rng.bytes::<16>())),
        _ => HostAuth::Password(secret(&rng.text(16))),
    };
    let tag_count = rng.below(4);
    let tags: Vec<String> = (0..tag_count).map(|_| rng.text(8)).collect();
    let group = if rng.below(2) == 0 {
        Some(ItemId(rng.bytes::<16>()))
    } else {
        None
    };
    let username = if rng.below(2) == 0 {
        Some(rng.text(8))
    } else {
        None
    };
    let port = u16::try_from(rng.below(65_536)).expect("below 65536");
    Host {
        id: ItemId(id),
        name: rng.text(12),
        group,
        hostname: format!("{}.example.test", rng.text(6)),
        port,
        username,
        tags,
        auth,
    }
}

/// Every non-secret and secret field, as one comparable line.
pub(super) fn summary(host: &Host) -> String {
    let auth = match &host.auth {
        HostAuth::Prompt => "prompt".to_owned(),
        HostAuth::Agent => "agent".to_owned(),
        HostAuth::Password(text) => format!("password:{}", text.expose_secret()),
        HostAuth::Key(key) => format!("key:{:?}", key.0),
    };
    format!(
        "{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{}",
        host.name,
        host.group.map(|group| group.0),
        host.hostname,
        host.port,
        host.username,
        host.tags,
        auth
    )
}

/// The bytes of a file that holds `records`, sealed the way every write seals it (ADR 0011, D2).
fn sealed_file(vault: &Vault, records: &[&RecordEnvelope]) -> Vec<u8> {
    let mut header = vault.header.clone();
    seal_header(&vault.vault_key, &mut header, records.len()).expect("seal");
    file::encode(&header, records).expect("encode")
}

pub(super) fn load_bytes(path: &Path, bytes: &[u8], key: &VaultKey) -> Result<Vault, VaultError> {
    let file = file::parse(bytes)?;
    Vault::load(path, file, copy_key(key))
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack
        .windows(needle.len())
        .any(|window| window == needle)
}

#[test]
fn create_then_open_with_the_right_password() {
    let dir = TestDir::new("create-open");
    let path = dir.vault_path();
    let (vault, code) = Vault::create_with_kdf(&path, secret(PASSWORD), floor()).expect("create");
    let text = code.expose_secret();
    assert_eq!(text.chars().filter(|&c| c != '-').count(), 56);
    assert_eq!(text.split('-').count(), 14);
    vault.lock();

    let reopened = Vault::open(&path, secret(PASSWORD)).expect("open with the right password");
    assert!(reopened.hosts().expect("hosts").is_empty());
}

#[test]
fn a_wrong_or_empty_password_is_wrong_password_and_never_a_panic() {
    let dir = TestDir::new("wrong-password");
    let path = dir.vault_path();
    let (vault, _code) = Vault::create_with_kdf(&path, secret(PASSWORD), floor()).expect("create");
    vault.lock();

    assert_eq!(
        Vault::open(&path, secret("Correct horse battery staple")).err(),
        Some(VaultError::WrongPassword)
    );
    assert_eq!(
        Vault::open(&path, secret("")).err(),
        Some(VaultError::WrongPassword)
    );
}

#[test]
fn paths_that_cannot_be_used_fail_before_any_key_work() {
    let dir = TestDir::new("bad-paths");
    let path = dir.vault_path();
    assert_eq!(
        Vault::open(&path, secret(PASSWORD)).err(),
        Some(VaultError::NotFound)
    );
    fs::write(&path, b"not a vault").expect("write");
    assert_eq!(
        Vault::create_with_kdf(&path, secret(PASSWORD), floor()).err(),
        Some(VaultError::AlreadyExists)
    );
    assert_eq!(
        Vault::open(&path, secret(PASSWORD)).err(),
        Some(VaultError::Format)
    );
}

#[test]
fn the_recovery_code_restores_access_and_replaces_only_the_password_slot() {
    let dir = TestDir::new("restore");
    let path = dir.vault_path();
    let (mut vault, code) =
        Vault::create_with_kdf(&path, secret(PASSWORD), floor()).expect("create");
    vault.put_host(host_with(4, 22)).expect("put");
    let before = vault.header.clone();
    vault.lock();

    // One changed character fails the checksum, so nothing is unwrapped.
    let mut typo = code.expose_secret().to_owned();
    let first = typo.remove(0);
    typo.insert(0, if first == 'A' { 'B' } else { 'A' });
    assert_eq!(
        Vault::restore(
            &path,
            secret(&typo),
            secret("new password"),
            WriterId::from_bytes([0x52; 16])
        )
        .err(),
        Some(VaultError::RecoveryInvalid)
    );

    // A well-formed code for another vault does not open this one.
    let stranger = encode_recovery_key(&generate_recovery_key().expect("generate"));
    assert_eq!(
        Vault::restore(
            &path,
            secret(stranger.expose_secret()),
            secret("new password"),
            WriterId::from_bytes([0x52; 16])
        )
        .err(),
        Some(VaultError::RecoveryInvalid)
    );

    // The right code restores access and sets the new password.
    let restored = Vault::restore(
        &path,
        secret(code.expose_secret()),
        secret("new password"),
        WriterId::from_bytes([0x52; 16]),
    )
    .expect("restore");
    assert_eq!(restored.header.header_revision, before.header_revision + 1);
    assert_eq!(restored.header.recovery_wrap, before.recovery_wrap);
    assert_ne!(restored.header.password_wrap, before.password_wrap);
    assert_eq!(restored.header.salt, before.salt);
    assert_eq!(restored.header.kdf, before.kdf);
    assert_eq!(restored.hosts().expect("hosts").len(), 1);
    restored.lock();

    assert_eq!(
        Vault::open(&path, secret(PASSWORD)).err(),
        Some(VaultError::WrongPassword),
        "the old password no longer opens the vault"
    );
    let reopened = Vault::open(&path, secret("new password")).expect("open with the new password");
    assert_eq!(reopened.hosts().expect("hosts").len(), 1);
    assert_eq!(reopened.header.header_revision, before.header_revision + 1);
}

#[test]
fn records_survive_a_reopen_and_revisions_count_updates() {
    let dir = TestDir::new("records");
    let path = dir.vault_path();
    let (mut vault, _code) =
        Vault::create_with_kdf(&path, secret(PASSWORD), floor()).expect("create");
    assert_eq!(vault.put_host(host_with(1, 22)).expect("put"), 1);
    assert_eq!(vault.put_host(host_with(1, 2200)).expect("update"), 2);
    assert_eq!(vault.put_host(host_with(2, 22)).expect("put"), 1);
    assert_eq!(vault.put_known_host(known_with(3)).expect("put"), 1);
    vault.remove_host(ItemId([2; 16])).expect("remove");
    assert_eq!(
        vault.remove_host(ItemId([2; 16])).err(),
        Some(VaultError::NotFound),
        "a deleted host cannot be deleted again"
    );
    assert_eq!(vault.records.len(), 5, "superseded history is kept");
    assert!(
        !format!("{vault:?}").contains("bmv"),
        "Debug prints no path"
    );
    vault.lock();

    let mut vault = Vault::open(&path, secret(PASSWORD)).expect("reopen");
    let hosts = vault.hosts().expect("hosts");
    assert_eq!(hosts.len(), 1);
    assert_eq!(hosts[0].id, ItemId([1; 16]));
    assert_eq!(hosts[0].port, 2200);
    assert_eq!(
        vault.get_host(ItemId([2; 16])).err(),
        Some(VaultError::NotFound)
    );
    assert_eq!(vault.known_hosts().expect("known").len(), 1);
    assert_eq!(vault.revision(ItemId([1; 16])).expect("revision"), 2);
    assert_eq!(vault.revision(ItemId([2; 16])).expect("revision"), 2);
    assert_eq!(
        vault.revision(ItemId([9; 16])).err(),
        Some(VaultError::NotFound)
    );

    // A deleted id can return. The new record continues from the tombstone.
    assert_eq!(vault.put_host(host_with(2, 23)).expect("return"), 3);
    assert_eq!(vault.hosts().expect("hosts").len(), 2);
}

#[test]
fn every_byte_flip_is_rejected_once_the_key_is_known() {
    // The Argon2id cost of an unlock is paid once here. Each flipped byte then goes through the same
    // parse, header MAC and record checks as `open`, with the Vault Key already known. The password path
    // (the password wrap, the salt and the cost fields) is covered by the sampled test below.
    let dir = TestDir::new("tamper-every-byte");
    let path = dir.vault_path();
    let (mut vault, _code) =
        Vault::create_with_kdf(&path, secret(PASSWORD), floor()).expect("create");
    vault.put_host(host_with(1, 22)).expect("put");
    vault.put_host(host_with(2, 22)).expect("put");
    vault.put_known_host(known_with(3)).expect("put");
    let key = copy_key(&vault.vault_key);
    let original = fs::read(&path).expect("read");

    drop(vault);
    let intact = load_bytes(&path, &original, &key).expect("the intact file loads");
    assert_eq!(intact.hosts().expect("hosts").len(), 2);

    drop(intact);
    for offset in 0..original.len() {
        for mask in [0x01u8, 0x80u8] {
            let mut tampered = original.clone();
            tampered[offset] ^= mask;
            match load_bytes(&path, &tampered, &key) {
                Err(VaultError::Integrity) | Err(VaultError::Format) => {}
                Err(other) => panic!("byte {offset}, mask {mask:#04x}: unexpected error {other:?}"),
                Ok(_) => panic!("byte {offset}, mask {mask:#04x}: a tampered file loaded"),
            }
        }
    }
}

#[test]
fn sampled_offsets_through_a_real_unlock_fail_with_the_expected_error() {
    // Offsets of the version 2 file layout in file.rs and file/header.rs: magic 0..8, vault_id 8..24,
    // format_version 24..28, header_id 28..44, writer 44..60, header_revision 60..68, key_epoch 68..72,
    // attempt_id 72..88, parent_count 88..92 (zero at genesis), body_len 92..96, body 96..281 (kdf_id 96,
    // m 97..101, t 101..105, p 105..109, salt 109..129 with its length, password wrap 129..205 with its nonce
    // at 133..157, recovery wrap 205..281), header_mac 281..313, record_count 313..317, first record 317.
    let dir = TestDir::new("tamper-sampled");
    let path = dir.vault_path();
    let (mut vault, _code) =
        Vault::create_with_kdf(&path, secret(PASSWORD), floor()).expect("create");
    vault.put_host(host_with(1, 22)).expect("put");
    vault.lock();
    let original = fs::read(&path).expect("read");

    let cases: [(usize, VaultError); 14] = [
        (0, VaultError::Format),
        (8, VaultError::WrongPassword),
        (28, VaultError::Integrity),
        (44, VaultError::Integrity),
        (60, VaultError::Integrity),
        (72, VaultError::Integrity),
        (88, VaultError::Format),
        (100, VaultError::WrongPassword),
        (113, VaultError::WrongPassword),
        (142, VaultError::WrongPassword),
        (182, VaultError::WrongPassword),
        (252, VaultError::Integrity),
        (281, VaultError::Integrity),
        (392, VaultError::Integrity),
    ];
    let tampered_path = dir.other_path("tampered.bmv");
    for (offset, expected) in cases {
        let mut tampered = original.clone();
        tampered[offset] ^= 0x01;
        fs::write(&tampered_path, &tampered).expect("write");
        assert_eq!(
            Vault::open(&tampered_path, secret(PASSWORD)).err(),
            Some(expected),
            "offset {offset}"
        );
    }
}

#[test]
fn random_host_sets_round_trip_through_the_encrypted_file() {
    let dir = TestDir::new("property");
    let path = dir.vault_path();
    let (vault, _code) = Vault::create_with_kdf(&path, secret(PASSWORD), floor()).expect("create");
    let mut vault = vault;
    let mut rng = Rng(0x5EED_0042);
    let mut model: BTreeMap<[u8; 16], String> = BTreeMap::new();

    for case in 0..5 {
        for _ in 0..rng.below(7) {
            let id = rng.bytes::<16>();
            let host = random_host(&mut rng, id);
            model.insert(id, summary(&host));
            vault.put_host(host).expect("put");
        }
        if !model.is_empty() && rng.below(2) == 0 {
            let id = *model.keys().nth(rng.below(model.len())).expect("a key");
            let host = random_host(&mut rng, id);
            model.insert(id, summary(&host));
            vault.put_host(host).expect("update");
        }
        if !model.is_empty() && rng.below(2) == 0 {
            let id = *model.keys().nth(rng.below(model.len())).expect("a key");
            vault.remove_host(ItemId(id)).expect("remove");
            model.remove(&id);
        }

        vault.lock();
        vault = Vault::open(&path, secret(PASSWORD)).expect("reopen");
        let got: BTreeMap<[u8; 16], String> = vault
            .hosts()
            .expect("hosts")
            .iter()
            .map(|host| (host.id.0, summary(host)))
            .collect();
        assert_eq!(got, model, "case {case}");
    }
}

#[test]
fn secret_fields_and_keys_never_appear_in_the_file_as_plaintext() {
    let dir = TestDir::new("plaintext");
    let path = dir.vault_path();
    let (mut vault, code) =
        Vault::create_with_kdf(&path, secret(PASSWORD), floor()).expect("create");
    let mut host = host_with(7, 2200);
    host.hostname = HOSTNAME_NEEDLE.to_owned();
    host.auth = HostAuth::Password(secret(SECRET_PASSWORD));
    vault.put_host(host).expect("put");
    vault.put_known_host(known_with(8)).expect("put");

    let file_bytes = fs::read(&path).expect("read");
    let recovery_key =
        decode_recovery_key(&secret(code.expose_secret())).expect("the code decodes");
    let wrap_key =
        derive_folder_wrap_key(&secret(PASSWORD), &vault.header.salt, &floor()).expect("derive");
    let needles: [&[u8]; 6] = [
        SECRET_PASSWORD.as_bytes(),
        HOSTNAME_NEEDLE.as_bytes(),
        &vault.vault_key.expose_bytes()[..],
        &recovery_key.expose_bytes()[..],
        &wrap_key.expose_bytes()[..],
        code.expose_secret().as_bytes(),
    ];
    for needle in needles {
        assert!(
            !contains(&file_bytes, needle),
            "a secret appears in the file"
        );
    }
    // The search can find bytes that are there: the magic is in the file.
    assert!(contains(&file_bytes, b"BMVAULT1"));
}

/// A record of item 5 with no parent. Two such records make a fork (ADR 0007, Forks and resolution).
fn root_record_payload(record_id: RecordId, port: u16) -> Payload {
    Payload {
        record_id,
        item_id: ItemId([5; 16]),
        item_type: ItemType::Host,
        parents: Vec::new(),
        revision: 1,
        body: Body::Item(Item::Host(host_with(5, port))),
    }
}

#[test]
fn a_fork_with_different_bodies_opens_and_blocks_reads_and_writes() {
    let dir = TestDir::new("fork-open");
    let path = dir.vault_path();
    let (mut vault, _code) =
        Vault::create_with_kdf(&path, secret(PASSWORD), floor()).expect("create");
    vault.put_host(host_with(5, 22)).expect("put");
    let key = copy_key(&vault.vault_key);

    let second_root = root_record_payload(RecordId([0xF0; 16]), 23);
    let forked = vault.seal_payload(&second_root).expect("seal");
    let mut records: Vec<&RecordEnvelope> = vault.records.iter().collect();
    records.push(&forked);
    let bytes = sealed_file(&vault, &records);
    fs::write(&path, &bytes).expect("write the forked file");

    drop(vault);
    let mut reopened = load_bytes(&path, &bytes, &key).expect("a fork with different bodies opens");
    assert_eq!(
        fs::read(&path).expect("read"),
        bytes,
        "opening a fork writes nothing"
    );
    assert_eq!(
        reopened.get_host(ItemId([5; 16])).err(),
        Some(VaultError::Fork)
    );
    assert_eq!(
        reopened.put_host(host_with(5, 24)).err(),
        Some(VaultError::Fork)
    );
    assert_eq!(
        fs::read(&path).expect("read"),
        bytes,
        "a refused write writes nothing"
    );
}

#[test]
fn identical_heads_are_one_version_and_opening_writes_nothing() {
    // ADR 0012: two heads with equal bodies are one version. Opening the file writes nothing, and the next edit names
    // both heads as its parents, so the file holds one head for the item again.
    let dir = TestDir::new("fork-identical-open");
    let path = dir.vault_path();
    let (mut vault, _code) =
        Vault::create_with_kdf(&path, secret(PASSWORD), floor()).expect("create");
    vault.put_host(host_with(5, 22)).expect("put");
    let key = copy_key(&vault.vault_key);
    let root_id = vault.records[0].record_id;

    let second_root = root_record_payload(RecordId([0xF0; 16]), 22);
    let forked = vault.seal_payload(&second_root).expect("seal");
    let mut records: Vec<&RecordEnvelope> = vault.records.iter().collect();
    records.push(&forked);
    let bytes = sealed_file(&vault, &records);
    fs::write(&path, &bytes).expect("write the file with two equal heads");

    drop(vault);
    let mut again = load_bytes(&path, &bytes, &key).expect("equal heads open");
    assert_eq!(
        fs::read(&path).expect("read"),
        bytes,
        "opening writes nothing"
    );
    assert!(
        again.forked_items().is_empty(),
        "equal heads are not a fork"
    );
    assert_eq!(
        again
            .get_host(ItemId([5; 16]))
            .expect("the item reads")
            .port,
        22
    );
    assert_eq!(
        again.fork_heads(ItemId([5; 16])).err(),
        Some(VaultError::NotForked)
    );

    again
        .put_host(host_with(5, 25))
        .expect("the next edit closes both heads");
    let on_disk = file::parse(&fs::read(&path).expect("read")).expect("parse");
    assert_eq!(on_disk.records.len(), 3, "the edit adds one record");
    let mut expected_parents = vec![root_id, RecordId([0xF0; 16])];
    expected_parents.sort_by_key(|id| id.0);
    assert_eq!(
        on_disk.records.last().expect("the edit").parents,
        expected_parents,
        "the edit names every head"
    );
}

#[test]
fn heads_follow_the_definition_of_a_fork_for_each_shape() {
    // Forks of 2 to 4 heads, with equal bodies (even cases) and different bodies (odd cases). Equal heads are one version,
    // and different bodies are a fork. Neither is written on open (ADR 0012). The file holds only the heads, so every case
    // has the same header and Vault Key and needs no Argon2id run.
    let dir = TestDir::new("fork-shapes");
    let path = dir.vault_path();
    let (vault, _code) = Vault::create_with_kdf(&path, secret(PASSWORD), floor()).expect("create");
    let key = copy_key(&vault.vault_key);

    for case in 0..24_u8 {
        let count: u8 = 2 + (case / 2) % 3;
        let identical = case % 2 == 0;
        let roots: Vec<Payload> = (0..count)
            .map(|index| {
                let port = if identical { 22 } else { 22 + u16::from(index) };
                root_record_payload(RecordId([0xE0 + index; 16]), port)
            })
            .collect();
        let sealed: Vec<RecordEnvelope> = roots
            .iter()
            .map(|root| vault.seal_payload(root).expect("seal"))
            .collect();
        let records: Vec<&RecordEnvelope> = sealed.iter().collect();
        let bytes = sealed_file(&vault, &records);
        let case_path = dir.other_path(&format!("case-{case}.bmv"));
        fs::write(&case_path, &bytes).expect("write the case file");

        let opened = load_bytes(&case_path, &bytes, &key).expect("the heads open");
        let on_disk = file::parse(&fs::read(&case_path).expect("read")).expect("parse");
        assert_eq!(
            on_disk.records.len(),
            usize::from(count),
            "case {case}: opening writes nothing"
        );
        if identical {
            assert!(
                opened.forked_items().is_empty(),
                "case {case}: equal heads are one version"
            );
            assert!(opened.get_host(ItemId([5; 16])).is_ok(), "case {case}");
        } else {
            assert_eq!(
                opened.get_host(ItemId([5; 16])).err(),
                Some(VaultError::Fork),
                "case {case}"
            );
        }
    }
}

#[test]
fn a_record_that_names_another_items_record_as_parent_is_an_integrity_error() {
    let dir = TestDir::new("foreign-parent");
    let path = dir.vault_path();
    let (mut vault, _code) =
        Vault::create_with_kdf(&path, secret(PASSWORD), floor()).expect("create");
    vault.put_host(host_with(5, 22)).expect("put");
    let key = copy_key(&vault.vault_key);
    let root_id = vault.records[0].record_id;

    // A record of another item that names the first item's record as its parent.
    let foreign = Payload {
        record_id: RecordId([0xF1; 16]),
        item_id: ItemId([6; 16]),
        item_type: ItemType::Host,
        parents: vec![root_id],
        revision: 2,
        body: Body::Item(Item::Host(host_with(6, 22))),
    };
    let foreign_env = vault.seal_payload(&foreign).expect("seal");
    let mut records: Vec<&RecordEnvelope> = vault.records.iter().collect();
    records.push(&foreign_env);
    let bytes = sealed_file(&vault, &records);
    drop(vault);
    assert_eq!(
        load_bytes(&path, &bytes, &key).err(),
        Some(VaultError::Integrity)
    );
}

#[test]
fn malformed_files_are_format_errors() {
    let dir = TestDir::new("malformed");
    let path = dir.vault_path();
    let (mut vault, _code) =
        Vault::create_with_kdf(&path, secret(PASSWORD), floor()).expect("create");
    vault.put_host(host_with(9, 22)).expect("put");
    vault.lock();
    let original = fs::read(&path).expect("read");

    let mut bad_magic = original.clone();
    bad_magic[0] = b'X';
    let mut bad_version = original.clone();
    bad_version[27] = 1;
    let mut bad_epoch = original.clone();
    bad_epoch[71] = 1;
    let mut bad_kdf_id = original.clone();
    bad_kdf_id[96] = 2;
    let mut trailing = original.clone();
    trailing.push(0);
    let cases: Vec<(&str, Vec<u8>)> = vec![
        ("bad magic", bad_magic),
        ("format version", bad_version),
        ("key epoch", bad_epoch),
        ("kdf id", bad_kdf_id),
        ("trailing byte", trailing),
        (
            "truncated last byte",
            original[..original.len() - 1].to_vec(),
        ),
        ("truncated header", original[..100].to_vec()),
        ("empty file", Vec::new()),
    ];
    let broken_path = dir.other_path("broken.bmv");
    for (name, bytes) in cases {
        assert_eq!(
            file::parse(&bytes).err(),
            Some(VaultError::Format),
            "{name}: parse"
        );
        fs::write(&broken_path, &bytes).expect("write");
        assert_eq!(
            Vault::open(&broken_path, secret(PASSWORD)).err(),
            Some(VaultError::Format),
            "{name}: open"
        );
    }
}

/// The KDF fields sit in the body right after the header: kdf_id at 44, memory_kib 45..49, iterations 49..53
/// and parallelism 105..109 (see the offsets comment above `sampled_offsets_through_a_real_unlock_fail_with_the_expected_error`).
/// Each out-of-range value must be a format error from `file::parse` and from `Vault::open`, and the check
/// runs before any Argon2 work (rule 14). Removing the `validate_kdf_params` call in `file/parse.rs` makes
/// this test fail.
#[test]
fn out_of_range_kdf_fields_are_format_errors_before_argon2() {
    let dir = TestDir::new("kdf-range");
    let path = dir.vault_path();
    let (mut vault, _code) =
        Vault::create_with_kdf(&path, secret(PASSWORD), floor()).expect("create");
    vault.put_host(host_with(9, 22)).expect("put");
    vault.lock();
    let original = fs::read(&path).expect("read");

    let with_u32 = |offset: usize, value: u32| {
        let mut bytes = original.clone();
        bytes[offset..offset + 4].copy_from_slice(&value.to_be_bytes());
        bytes
    };
    let cases: Vec<(&str, Vec<u8>)> = vec![
        (
            "memory below the floor",
            with_u32(97, ARGON2ID_FLOOR_MEMORY_KIB - 1),
        ),
        (
            "memory above the ceiling",
            with_u32(97, ARGON2ID_CEILING_MEMORY_KIB + 1),
        ),
        ("memory zero", with_u32(97, 0)),
        (
            "iterations below the floor",
            with_u32(101, ARGON2ID_FLOOR_ITERATIONS - 1),
        ),
        (
            "iterations above the ceiling",
            with_u32(101, ARGON2ID_CEILING_ITERATIONS + 1),
        ),
        ("parallelism zero", with_u32(105, 0)),
        (
            "parallelism above the ceiling",
            with_u32(105, ARGON2ID_CEILING_PARALLELISM + 1),
        ),
    ];
    let broken_path = dir.other_path("kdf-range.bmv");
    for (name, bytes) in cases {
        assert_eq!(
            file::parse(&bytes).err(),
            Some(VaultError::Format),
            "{name}: parse"
        );
        fs::write(&broken_path, &bytes).expect("write");
        assert_eq!(
            Vault::open(&broken_path, secret(PASSWORD)).err(),
            Some(VaultError::Format),
            "{name}: open"
        );
    }
}

/// The canary values of the test below. Each one is written into a different kind of record.
const CANARY_MASTER: &str = "canary-master-password-4e1d";
const CANARY_HOST_PASSWORD: &str = "canary-host-password-9a72";
const CANARY_HOSTNAME: &str = "canary-host-1d6e.example.test";
const CANARY_NAME: &str = "canary-name-ab90";
const CANARY_USERNAME: &str = "canary-user-0e2f";
const CANARY_TAG: &str = "canary-tag-77c1";
const CANARY_KEY_BODY: &str = "canary-key-body-c3f0";
const CANARY_PASSPHRASE: &str = "canary-passphrase-58bb";
const CANARY_FINGERPRINT: &str = "SHA256:canary-fingerprint-e6a4";

/// The raw bytes of a canary, its lower-case hex and its upper-case hex. Each form must be absent from every
/// file of a vault. Base64 is checked in the core integration test, where the base64 crate is available.
fn canary_forms(canary: &str) -> Vec<Vec<u8>> {
    let raw = canary.as_bytes().to_vec();
    let lower: String = raw.iter().map(|byte| format!("{byte:02x}")).collect();
    vec![
        raw,
        lower.to_ascii_uppercase().into_bytes(),
        lower.into_bytes(),
    ]
}

#[test]
fn canaries_in_every_record_kind_never_reach_the_file_in_any_form() {
    let dir = TestDir::new("canary-vault");
    let path = dir.vault_path();
    let (mut vault, _code) =
        Vault::create_with_kdf(&path, secret(CANARY_MASTER), floor()).expect("create");

    let mut host = host_with(3, 2200);
    host.name = CANARY_NAME.to_owned();
    host.hostname = CANARY_HOSTNAME.to_owned();
    host.username = Some(CANARY_USERNAME.to_owned());
    host.tags = vec![CANARY_TAG.to_owned()];
    host.auth = HostAuth::Password(secret(CANARY_HOST_PASSWORD));
    vault.put_host(host).expect("put host");

    let mut key = ssh_key_with(4, Some(CANARY_PASSPHRASE));
    key.pem = SecretBytes::new(
        format!("-----BEGIN OPENSSH PRIVATE KEY-----\n{CANARY_KEY_BODY}\n").into_bytes(),
    );
    vault.put_ssh_key(key).expect("put key");

    let mut known = known_with(5);
    known.hostname = CANARY_HOSTNAME.to_owned();
    known.fingerprint = CANARY_FINGERPRINT.to_owned();
    vault.put_known_host(known).expect("put known host");
    vault.lock();

    let file_bytes = fs::read(&path).expect("read");
    // The scan must be able to find a canary that is there: the same forms are found in a control buffer.
    assert!(
        canary_forms(CANARY_NAME)
            .iter()
            .any(|form| contains(CANARY_NAME.as_bytes(), form))
    );
    let canaries = [
        CANARY_MASTER,
        CANARY_HOST_PASSWORD,
        CANARY_HOSTNAME,
        CANARY_NAME,
        CANARY_USERNAME,
        CANARY_TAG,
        CANARY_KEY_BODY,
        CANARY_PASSPHRASE,
        CANARY_FINGERPRINT,
    ];
    for canary in canaries {
        for form in canary_forms(canary) {
            assert!(
                !contains(&file_bytes, &form),
                "the canary {canary} appears in the file in one of its forms"
            );
        }
    }
    assert!(contains(&file_bytes, b"BMVAULT1"));
}

#[test]
fn a_failed_atomic_write_leaves_no_temporary_file_and_no_canary() {
    let dir = TestDir::new("canary-temp");
    // A non-empty folder as the target: the rename fails on every platform, after the temporary file is written.
    let target = dir.other_path("target.bmv");
    fs::create_dir_all(target.join("occupied")).expect("the blocking folder");
    let error = crate::file::write_atomic(&target, CANARY_MASTER.as_bytes());
    assert!(
        error.is_err(),
        "the write must fail when the target is a folder"
    );

    let temp = dir.other_path(".target.bmv.tmp");
    assert!(!temp.exists(), "the temporary file was not removed");
    let names: Vec<PathBuf> = fs::read_dir(dir.0.as_path())
        .expect("list")
        .map(|entry| entry.expect("entry").path())
        .collect();
    for name in names {
        if name.is_file() {
            let bytes = fs::read(&name).expect("read");
            for form in canary_forms(CANARY_MASTER) {
                assert!(
                    !contains(&bytes, &form),
                    "a canary is left in {}",
                    name.display()
                );
            }
        }
    }
}

#[test]
fn a_host_debug_line_shows_no_name_host_name_or_password() {
    let host = host_with(3, 22);
    let text = format!("{host:?}");
    assert!(!text.contains("host 3"));
    assert!(!text.contains("h3.example.test"));
    assert!(!text.contains("pw-3"));
    assert!(text.contains("Password"));

    let known = format!("{:?}", known_with(4));
    assert!(!known.contains("k4.example.test"));
}

#[test]
fn groups_round_trip_in_id_order_and_match_names_exactly() {
    let dir = TestDir::new("groups");
    let path = dir.vault_path();
    let (mut vault, _code) =
        Vault::create_with_kdf(&path, secret(PASSWORD), floor()).expect("create");
    vault
        .put_group(Group {
            id: ItemId([2; 16]),
            name: "Lab".to_owned(),
        })
        .expect("put");
    vault
        .put_group(Group {
            id: ItemId([1; 16]),
            name: "prod".to_owned(),
        })
        .expect("put");
    assert_eq!(
        vault
            .put_group(Group {
                id: ItemId([2; 16]),
                name: "Lab 2".to_owned(),
            })
            .expect("rename"),
        2,
        "a second record for the same group id"
    );
    vault.lock();

    let vault = Vault::open(&path, secret(PASSWORD)).expect("reopen");
    let names: Vec<String> = vault
        .groups()
        .expect("groups")
        .into_iter()
        .map(|group| group.name)
        .collect();
    assert_eq!(names, vec!["prod".to_owned(), "Lab 2".to_owned()]);
    assert_eq!(
        vault
            .get_group_by_name("prod")
            .expect("lookup")
            .map(|group| group.id),
        Some(ItemId([1; 16]))
    );
    assert!(
        vault.get_group_by_name("Prod").expect("lookup").is_none(),
        "the match is case-sensitive"
    );
    assert!(
        vault.get_group_by_name("Lab").expect("lookup").is_none(),
        "the old name no longer matches"
    );
    assert!(vault.get_group_by_name("absent").expect("lookup").is_none());
}

#[test]
fn ssh_keys_round_trip_through_a_reopen_with_their_passphrase() {
    let dir = TestDir::new("keys");
    let path = dir.vault_path();
    let (mut vault, _code) =
        Vault::create_with_kdf(&path, secret(PASSWORD), floor()).expect("create");
    vault
        .put_ssh_key(ssh_key_with(5, Some(PASSPHRASE_NEEDLE)))
        .expect("put");
    vault.put_ssh_key(ssh_key_with(6, None)).expect("put");
    assert!(
        vault.get_ssh_key(ItemId([9; 16])).expect("get").is_none(),
        "an unknown key id is None, not an error"
    );
    vault.lock();

    let vault = Vault::open(&path, secret(PASSWORD)).expect("reopen");
    let key = vault
        .get_ssh_key(ItemId([5; 16]))
        .expect("get")
        .expect("the key is stored");
    assert_eq!(key.name, "key 5");
    assert_eq!(key.pem.expose_secret(), format!("{PEM_NEEDLE}5").as_bytes());
    assert_eq!(
        key.passphrase.as_ref().map(SecretString::expose_secret),
        Some(PASSPHRASE_NEEDLE)
    );
    let plain = vault
        .get_ssh_key(ItemId([6; 16]))
        .expect("get")
        .expect("the key is stored");
    assert!(plain.passphrase.is_none(), "no passphrase stays absent");
}

#[test]
fn a_key_that_a_host_refers_to_is_kept_until_the_host_is_removed() {
    let dir = TestDir::new("key-in-use");
    let path = dir.vault_path();
    let (mut vault, _code) =
        Vault::create_with_kdf(&path, secret(PASSWORD), floor()).expect("create");
    vault.put_ssh_key(ssh_key_with(5, None)).expect("put");
    let mut host = host_with(4, 22);
    host.auth = HostAuth::Key(ItemId([5; 16]));
    vault.put_host(host).expect("put");
    let bytes_before = fs::read(&path).expect("read");

    assert_eq!(
        vault.remove_ssh_key(ItemId([5; 16])).err(),
        Some(VaultError::InUse),
        "a referenced key is refused"
    );
    assert_eq!(
        fs::read(&path).expect("read"),
        bytes_before,
        "a refused removal writes nothing"
    );
    assert!(vault.get_ssh_key(ItemId([5; 16])).expect("get").is_some());

    vault.remove_host(ItemId([4; 16])).expect("remove the host");
    vault
        .remove_ssh_key(ItemId([5; 16]))
        .expect("the unreferenced key is removed");
    assert!(vault.get_ssh_key(ItemId([5; 16])).expect("get").is_none());
    assert_eq!(
        vault.remove_ssh_key(ItemId([5; 16])).err(),
        Some(VaultError::NotFound),
        "a removed key cannot be removed again"
    );
    assert_eq!(
        vault.remove_ssh_key(ItemId([4; 16])).err(),
        Some(VaultError::NotFound),
        "a host id is not a key"
    );
}

#[test]
fn an_id_of_another_item_type_is_refused_for_groups_and_keys() {
    let dir = TestDir::new("type-clash");
    let path = dir.vault_path();
    let (mut vault, _code) =
        Vault::create_with_kdf(&path, secret(PASSWORD), floor()).expect("create");
    vault.put_host(host_with(4, 22)).expect("put");
    assert_eq!(
        vault
            .put_group(Group {
                id: ItemId([4; 16]),
                name: "clash".to_owned(),
            })
            .err(),
        Some(VaultError::AlreadyExists)
    );
    assert_eq!(
        vault.put_ssh_key(ssh_key_with(4, None)).err(),
        Some(VaultError::AlreadyExists)
    );
}

#[test]
fn pem_bytes_passphrases_and_group_names_never_appear_in_the_file_as_plaintext() {
    let dir = TestDir::new("key-plaintext");
    let path = dir.vault_path();
    let (mut vault, _code) =
        Vault::create_with_kdf(&path, secret(PASSWORD), floor()).expect("create");
    vault
        .put_group(Group {
            id: ItemId([1; 16]),
            name: GROUP_NAME_NEEDLE.to_owned(),
        })
        .expect("put");
    vault
        .put_ssh_key(SshKey {
            id: ItemId([2; 16]),
            name: "key name".to_owned(),
            pem: SecretBytes::new(PEM_NEEDLE.as_bytes().to_vec()),
            passphrase: Some(secret(PASSPHRASE_NEEDLE)),
        })
        .expect("put");
    vault.lock();

    let file_bytes = fs::read(&path).expect("read");
    let needles: [&[u8]; 4] = [
        PEM_NEEDLE.as_bytes(),
        b"key-body-needle-9c1e",
        PASSPHRASE_NEEDLE.as_bytes(),
        GROUP_NAME_NEEDLE.as_bytes(),
    ];
    for needle in needles {
        assert!(
            !contains(&file_bytes, needle),
            "a group or key secret appears in the file"
        );
    }

    // The records decrypt to the same bytes after a reopen.
    let vault = Vault::open(&path, secret(PASSWORD)).expect("reopen");
    let key = vault
        .get_ssh_key(ItemId([2; 16]))
        .expect("get")
        .expect("stored");
    assert_eq!(key.pem.expose_secret(), PEM_NEEDLE.as_bytes());
    assert_eq!(
        vault
            .get_group_by_name(GROUP_NAME_NEEDLE)
            .expect("lookup")
            .map(|g| g.id),
        Some(ItemId([1; 16]))
    );
}

#[test]
fn every_byte_flip_of_a_group_and_a_key_record_is_rejected() {
    let dir = TestDir::new("tamper-keys");
    let path = dir.vault_path();
    let (mut vault, _code) =
        Vault::create_with_kdf(&path, secret(PASSWORD), floor()).expect("create");
    vault
        .put_group(Group {
            id: ItemId([1; 16]),
            name: "lab".to_owned(),
        })
        .expect("put");
    vault
        .put_ssh_key(ssh_key_with(2, Some("phrase")))
        .expect("put");
    let mut host = host_with(3, 22);
    host.group = Some(ItemId([1; 16]));
    host.auth = HostAuth::Key(ItemId([2; 16]));
    vault.put_host(host).expect("put");
    let key = copy_key(&vault.vault_key);
    let original = fs::read(&path).expect("read");

    drop(vault);
    let intact = load_bytes(&path, &original, &key).expect("the intact file loads");
    assert_eq!(intact.groups().expect("groups").len(), 1);
    assert!(intact.get_ssh_key(ItemId([2; 16])).expect("get").is_some());

    drop(intact);
    for offset in 0..original.len() {
        for mask in [0x01u8, 0x80u8] {
            let mut tampered = original.clone();
            tampered[offset] ^= mask;
            match load_bytes(&path, &tampered, &key) {
                Err(VaultError::Integrity) | Err(VaultError::Format) => {}
                Err(other) => panic!("byte {offset}, mask {mask:#04x}: unexpected error {other:?}"),
                Ok(_) => panic!("byte {offset}, mask {mask:#04x}: a tampered file loaded"),
            }
        }
    }
}

#[test]
fn archiving_a_known_host_keeps_its_key_and_survives_a_reopen() {
    let dir = TestDir::new("known-archive");
    let path = dir.vault_path();
    let (mut vault, _code) =
        Vault::create_with_kdf(&path, secret(PASSWORD), floor()).expect("create");
    let known = known_with(8);
    let id = known.id;
    let key = known.public_key.clone();
    vault.put_known_host(known).expect("put");

    vault
        .archive_known_host(id, 1_700_000_900)
        .expect("the host is archived");
    drop(vault);

    let reopened = Vault::open(&path, secret(PASSWORD)).expect("the vault reopens");
    let stored = reopened.known_hosts().expect("read");
    assert_eq!(stored.len(), 1, "the record stays in the vault");
    assert_eq!(stored[0].replaced_at, Some(1_700_000_900));
    assert_eq!(
        stored[0].public_key, key,
        "the replaced key is kept as history"
    );
}

#[test]
fn archiving_twice_or_an_unknown_host_is_not_found() {
    let dir = TestDir::new("known-archive-twice");
    let path = dir.vault_path();
    let (mut vault, _code) =
        Vault::create_with_kdf(&path, secret(PASSWORD), floor()).expect("create");
    let known = known_with(9);
    let id = known.id;
    vault.put_known_host(known).expect("put");
    vault.archive_known_host(id, 1).expect("the first archive");

    assert_eq!(
        vault.archive_known_host(id, 2).err(),
        Some(VaultError::NotFound)
    );
    assert_eq!(
        vault.archive_known_host(ItemId([0xEE; 16]), 3).err(),
        Some(VaultError::NotFound)
    );
}

#[test]
fn removing_a_known_host_removes_a_replaced_one_too() {
    let dir = TestDir::new("known-remove");
    let path = dir.vault_path();
    let (mut vault, _code) =
        Vault::create_with_kdf(&path, secret(PASSWORD), floor()).expect("create");
    let known = known_with(10);
    let id = known.id;
    vault.put_known_host(known).expect("put");
    vault.archive_known_host(id, 1).expect("archive");

    vault
        .remove_known_host(id)
        .expect("the replaced key is removed");
    assert!(vault.known_hosts().expect("read").is_empty());
    assert_eq!(
        vault.remove_known_host(id).err(),
        Some(VaultError::NotFound)
    );
}

#[test]
fn a_restore_names_the_previous_header_as_its_parent_and_is_written_by_the_restoring_device() {
    // ADR 0011, D2 and D10: a password change is a successor of the header it changes. It names that header as its
    // parent, and it keeps the writer and the attempt id. The header MAC covers the parent list, so a changed parent
    // byte is an integrity error.
    let dir = TestDir::new("d10-parent");
    let path = dir.vault_path();
    let (vault, code) = Vault::create_with_kdf(&path, secret(PASSWORD), floor()).expect("create");
    let before = vault.header.clone();
    vault.lock();
    assert!(
        before.parents.is_empty(),
        "the genesis header has no parent"
    );
    assert_eq!(
        before.attempt_id, [0; 16],
        "the genesis header is not a rotation attempt"
    );

    let restored = Vault::restore(
        &path,
        secret(code.expose_secret()),
        secret("new password"),
        WriterId::from_bytes([0x52; 16]),
    )
    .expect("restore");
    assert_eq!(restored.header.parents, vec![before.header_id]);
    assert_ne!(restored.header.header_id, before.header_id);
    assert_eq!(
        restored.header.writer,
        WriterId::from_bytes([0x52; 16]),
        "the restoring device writes the successor, not the device that made the file"
    );
    assert_eq!(restored.header.attempt_id, before.attempt_id);
    restored.lock();

    // The parent list starts at 88: parent_count 88..92, then the first parent id.
    let original = fs::read(&path).expect("read");
    let mut tampered = original.clone();
    tampered[92] ^= 0x01;
    let tampered_path = dir.other_path("parent.bmv");
    fs::write(&tampered_path, &tampered).expect("write");
    assert_eq!(
        Vault::open(&tampered_path, secret("new password")).err(),
        Some(VaultError::Integrity)
    );
}

#[test]
fn a_parent_count_above_the_bound_is_a_format_error_before_the_parents_are_read() {
    let dir = TestDir::new("d10-bound");
    let path = dir.vault_path();
    let (vault, _code) = Vault::create_with_kdf(&path, secret(PASSWORD), floor()).expect("create");
    vault.lock();
    let mut bytes = fs::read(&path).expect("read");
    let too_many = u32::try_from(crate::file::MAX_PARENTS + 1).expect("small");
    bytes[88..92].copy_from_slice(&too_many.to_be_bytes());
    assert_eq!(file::parse(&bytes).err(), Some(VaultError::Format));
}

#[test]
fn a_header_with_more_parents_than_the_bound_is_not_written() {
    // The writer enforces the bound the parser enforces, so no file is written that open would refuse (ADR 0011, D10).
    let dir = TestDir::new("d10-write-bound");
    let path = dir.vault_path();
    let (vault, _code) = Vault::create_with_kdf(&path, secret(PASSWORD), floor()).expect("create");
    let mut header = vault.header.clone();
    header.parents = (0..=file::MAX_PARENTS)
        .map(|i| betterm_sync::HeaderId([u8::try_from(i).expect("small"); 16]))
        .collect();
    assert_eq!(file::encode(&header, &[]).err(), Some(VaultError::Format));

    header.parents.truncate(file::MAX_PARENTS);
    let bytes = file::encode(&header, &[]).expect("the bound itself is accepted");
    let parsed = file::parse(&bytes).expect("the bound itself parses");
    assert_eq!(parsed.header.parents.len(), file::MAX_PARENTS);
}

#[test]
fn a_folder_header_round_trips_and_verifies_under_the_vault_key() {
    // ADR 0011, D4 and D10: the folder file is the header bytes, and a device verifies them with the vault's key.
    let dir = TestDir::new("folder-header");
    let path = dir.vault_path();
    let (vault, _code) = Vault::create_with_kdf(&path, secret(PASSWORD), floor()).expect("create");
    let (id, bytes) = vault.folder_header().expect("folder header");
    assert_eq!(id, vault.header.header_id);
    let meta = vault.verify_folder_header(&bytes).expect("verifies");
    assert_eq!(meta.id, id);
    assert_eq!(meta.writer, vault.header.writer);
    assert!(meta.parents.is_empty(), "the genesis header has no parent");
    assert_eq!(meta.key_epoch, 0);
}

#[test]
fn a_changed_folder_header_fails_verification_with_integrity() {
    let dir = TestDir::new("folder-header-tamper");
    let path = dir.vault_path();
    let (vault, _code) = Vault::create_with_kdf(&path, secret(PASSWORD), floor()).expect("create");
    let (_id, mut bytes) = vault.folder_header().expect("folder header");
    // The writer is at 44..60 in the header layout. The MAC covers it, so a changed writer is an integrity error.
    bytes[44] ^= 0x01;
    assert_eq!(
        vault.verify_folder_header(&bytes).err(),
        Some(VaultError::Integrity)
    );
}

#[test]
fn two_headers_of_one_parent_select_the_higher_writer() {
    // ADR 0011, D3: two headers built from one parent at one epoch are a fork. Selection picks the higher writer,
    // and both verify under the vault's key, so the choice depends only on the headers.
    let dir = TestDir::new("folder-header-fork");
    let path = dir.vault_path();
    let (vault, _code) = Vault::create_with_kdf(&path, secret(PASSWORD), floor()).expect("create");
    let genesis = vault.header.clone();
    let genesis_meta = vault
        .verify_folder_header(&file::encode_header(&genesis).expect("encode"))
        .expect("genesis verifies");

    let fork = |id: u8, writer_byte: u8| {
        let mut header = genesis.clone();
        header.header_id = betterm_sync::HeaderId([id; 16]);
        header.writer = betterm_sync::WriterId::from_bytes([writer_byte; 16]);
        header.parents = vec![genesis.header_id];
        seal_header(&vault.vault_key, &mut header, 0).expect("mac");
        let bytes = file::encode_header(&header).expect("encode");
        vault
            .verify_folder_header(&bytes)
            .expect("the fork verifies")
    };
    let low = fork(0x21, 0x01);
    let high = fork(0x22, 0xff);

    let selection = betterm_sync::select_header(&[genesis_meta, low, high.clone()]);
    assert_eq!(
        selection,
        Ok(betterm_sync::Selection::Selected(high.id)),
        "the higher writer wins between the two leaves"
    );
}

#[test]
fn a_record_another_device_wrote_is_accepted_and_its_item_shows() {
    // ADR 0007 accept rule, ADR 0011 D4: a second device is a copy of the file under the same key. Its new record,
    // accepted here, adds its item, and an identical repeat changes nothing.
    let dir = TestDir::new("accept-new");
    let path_a = dir.vault_path();
    let (mut a, _code) =
        Vault::create_with_kdf(&path_a, secret(PASSWORD), floor()).expect("create");
    a.put_host(host_with(1, 22)).expect("put");
    let path_b = dir.other_path("b.bmv");
    fs::copy(&path_a, &path_b).expect("copy");
    let mut b = Vault::open(&path_b, secret(PASSWORD)).expect("open the copy");
    b.put_host(host_with(2, 22)).expect("b puts");
    let b_new = b.record_bytes().expect("bytes").pop().expect("a record").1;

    assert_eq!(
        a.accept_record_bytes(&b_new).expect("accept"),
        AcceptOutcome::Accepted
    );
    assert_eq!(a.hosts().expect("hosts").len(), 2);
    assert_eq!(
        a.accept_record_bytes(&b_new).expect("repeat"),
        AcceptOutcome::Identical
    );
    assert_eq!(a.hosts().expect("hosts").len(), 2);
}

#[test]
fn a_record_whose_parent_is_missing_waits_and_then_applies() {
    // The second device edits an item that the first holds. A third copy, made before the item existed, holds neither
    // record, so the edit waits until its parent arrives (ADR 0007, PENDING).
    let dir = TestDir::new("accept-pending");
    let path_a = dir.vault_path();
    let (mut a, _code) =
        Vault::create_with_kdf(&path_a, secret(PASSWORD), floor()).expect("create");
    let path_c = dir.other_path("c.bmv");
    fs::copy(&path_a, &path_c).expect("copy before the item");
    let mut c = Vault::open(&path_c, secret(PASSWORD)).expect("open c");

    a.put_host(host_with(1, 22)).expect("a creates the item");
    let path_b = dir.other_path("b.bmv");
    fs::copy(&path_a, &path_b).expect("copy after the item");
    let mut b = Vault::open(&path_b, secret(PASSWORD)).expect("open b");
    b.put_host(host_with(1, 2222)).expect("b edits the item");
    let records = b.record_bytes().expect("bytes");
    let (_, parent) = records[0].clone();
    let (_, child) = records[1].clone();

    assert_eq!(
        c.accept_record_bytes(&child).expect("child"),
        AcceptOutcome::Pending
    );
    assert_eq!(
        c.accept_record_bytes(&parent).expect("parent"),
        AcceptOutcome::Accepted
    );
    assert_eq!(
        c.accept_record_bytes(&child).expect("child again"),
        AcceptOutcome::Accepted
    );
    let hosts = c.hosts().expect("hosts");
    assert_eq!(hosts.len(), 1);
    assert_eq!(summary(&hosts[0]), summary(&host_with(1, 2222)));
}

#[test]
fn a_batch_gives_each_record_the_outcome_it_gets_alone_and_writes_only_when_one_is_accepted() {
    // ADR 0011, D4: a batch is one round of a pull. The outcome of each record is the outcome it would get one at a time, in the
    // same order, and the file is written only when a record was accepted.
    let dir = TestDir::new("accept-batch");
    let path_a = dir.vault_path();
    let (mut a, _code) =
        Vault::create_with_kdf(&path_a, secret(PASSWORD), floor()).expect("create");
    let path_c = dir.other_path("c.bmv");
    fs::copy(&path_a, &path_c).expect("copy before the item");
    let mut c = Vault::open(&path_c, secret(PASSWORD)).expect("open c");

    a.put_host(host_with(1, 22)).expect("a creates the item");
    let path_b = dir.other_path("b.bmv");
    fs::copy(&path_a, &path_b).expect("copy after the item");
    let mut b = Vault::open(&path_b, secret(PASSWORD)).expect("open b");
    b.put_host(host_with(1, 2222)).expect("b edits the item");
    let records = b.record_bytes().expect("bytes");
    let (_, parent) = records[0].clone();
    let (_, child) = records[1].clone();
    let mut damaged = parent.clone();
    let last = damaged.len() - 1;
    damaged[last] ^= 0x01;

    let before_refused = fs::read(&path_c).expect("the file before");
    let refused_only = c
        .accept_records(std::slice::from_ref(&damaged))
        .expect("a batch of one refused record");
    assert_eq!(refused_only, vec![Err(VaultError::Integrity)]);
    assert_eq!(
        fs::read(&path_c).expect("the file after"),
        before_refused,
        "a batch that accepts nothing does not write"
    );

    let outcomes = c
        .accept_records(&[child.clone(), parent.clone(), damaged, parent.clone()])
        .expect("the batch");
    assert_eq!(
        outcomes,
        vec![
            Ok(AcceptOutcome::Pending),
            Ok(AcceptOutcome::Accepted),
            Err(VaultError::Integrity),
            Ok(AcceptOutcome::Identical),
        ]
    );
    assert_eq!(
        c.accept_records(std::slice::from_ref(&child))
            .expect("the child, now that its parent is held"),
        vec![Ok(AcceptOutcome::Accepted)]
    );
    let hosts = c.hosts().expect("hosts");
    assert_eq!(hosts.len(), 1);
    assert_eq!(summary(&hosts[0]), summary(&host_with(1, 2222)));

    // The file on disk holds what memory holds, so a reopened vault shows the same host.
    drop(c);
    let reopened = Vault::open(&path_c, secret(PASSWORD)).expect("reopen c");
    assert_eq!(reopened.hosts().expect("hosts").len(), 1);
}

#[test]
fn a_record_that_breaks_its_item_is_refused_alone_and_the_rest_of_the_batch_is_kept() {
    // ADR 0007, Record format: a record's parents are records of its own item. A record that verifies on its own, and names
    // a parent of another item, breaks the index of the whole batch. The batch is then taken one record at a time, so that
    // record is refused, and the other records are accepted.
    let dir = TestDir::new("accept-broken-item");
    let path_a = dir.vault_path();
    let (mut a, _code) =
        Vault::create_with_kdf(&path_a, secret(PASSWORD), floor()).expect("create");
    let path_c = dir.other_path("c.bmv");
    fs::copy(&path_a, &path_c).expect("copy before the items");
    let mut c = Vault::open(&path_c, secret(PASSWORD)).expect("open c");

    a.put_host(host_with(1, 22)).expect("item one");
    a.put_host(host_with(2, 22)).expect("item two");
    let records = a.record_bytes().expect("bytes");
    let (_, first) = records[0].clone();
    let (_, second) = records[1].clone();
    let other_item_head = a.records[1].record_id;

    // A record of item one whose parent is the record of item two. It seals and verifies, and its item is broken.
    let payload = Payload {
        record_id: RecordId(random_array::<16>().expect("random")),
        item_id: Item::Host(host_with(1, 22)).id(),
        item_type: ItemType::Host,
        parents: vec![other_item_head],
        revision: 2,
        body: Body::Item(Item::Host(host_with(1, 2222))),
    };
    let sealed = a.seal_payload(&payload).expect("sealed");
    let broken = file::encode_record_bytes(&sealed).expect("bytes");

    let outcomes = c
        .accept_records(&[first, second, broken])
        .expect("the batch is kept");
    assert_eq!(
        outcomes,
        vec![
            Ok(AcceptOutcome::Accepted),
            Ok(AcceptOutcome::Accepted),
            Err(VaultError::Integrity),
        ]
    );
    assert_eq!(c.hosts().expect("hosts").len(), 2, "both items are held");
    assert_eq!(
        c.records.len(),
        2,
        "the record that broke its item is not stored"
    );
}

#[test]
fn a_record_that_does_not_verify_is_an_integrity_error_and_is_not_applied() {
    let dir = TestDir::new("accept-tamper");
    let path_a = dir.vault_path();
    let (mut a, _code) =
        Vault::create_with_kdf(&path_a, secret(PASSWORD), floor()).expect("create");
    let path_b = dir.other_path("b.bmv");
    fs::copy(&path_a, &path_b).expect("copy");
    let mut b = Vault::open(&path_b, secret(PASSWORD)).expect("open");
    b.put_host(host_with(3, 22)).expect("b puts");
    let mut bytes = b.record_bytes().expect("bytes").pop().expect("a record").1;
    let last = bytes.len() - 1;
    bytes[last] ^= 0x01;

    assert_eq!(
        a.accept_record_bytes(&bytes).err(),
        Some(VaultError::Integrity)
    );
    assert!(a.hosts().expect("hosts").is_empty());
}

#[test]
fn concurrent_edits_of_one_item_fork_and_refuse_a_local_edit() {
    // Two devices edit the same item from the same record. The fork is kept, and the item refuses a further edit
    // until the user resolves it (ADR 0007, forks).
    let dir = TestDir::new("accept-fork");
    let path_a = dir.vault_path();
    let (mut a, _code) =
        Vault::create_with_kdf(&path_a, secret(PASSWORD), floor()).expect("create");
    a.put_host(host_with(4, 22)).expect("create the item");
    let path_b = dir.other_path("b.bmv");
    fs::copy(&path_a, &path_b).expect("copy");
    let mut b = Vault::open(&path_b, secret(PASSWORD)).expect("open");

    a.put_host(host_with(4, 2200)).expect("a edits");
    b.put_host(host_with(4, 2201))
        .expect("b edits the same base");
    let b_edit = b.record_bytes().expect("bytes").pop().expect("a record").1;

    assert_eq!(
        a.accept_record_bytes(&b_edit).expect("accept"),
        AcceptOutcome::Accepted
    );
    assert_eq!(a.put_host(host_with(4, 2202)).err(), Some(VaultError::Fork));
}

#[test]
fn accepting_a_chain_in_any_order_reaches_the_same_items() {
    // A property over the orders that matter: the same records, accepted in either order and retried while pending,
    // give the same item (rule 3, merge changes ship with property tests).
    let dir = TestDir::new("accept-order");
    let path_a = dir.vault_path();
    let (mut a, _code) =
        Vault::create_with_kdf(&path_a, secret(PASSWORD), floor()).expect("create");
    a.put_host(host_with(5, 22)).expect("create the item");
    let path_b = dir.other_path("b.bmv");
    fs::copy(&path_a, &path_b).expect("copy");
    let mut b = Vault::open(&path_b, secret(PASSWORD)).expect("open");
    b.put_host(host_with(5, 23)).expect("first edit");
    b.put_host(host_with(5, 24)).expect("second edit");
    let chain: Vec<Vec<u8>> = b
        .record_bytes()
        .expect("bytes")
        .into_iter()
        .map(|(_, bytes)| bytes)
        .collect();

    let orders = [[0usize, 1, 2], [2, 1, 0], [1, 2, 0]];
    let mut results = Vec::new();
    for (round, order) in orders.iter().enumerate() {
        let path = dir.other_path(&format!("order-{round}.bmv"));
        fs::copy(&path_a, &path).expect("copy");
        let mut copy = Vault::open(&path, secret(PASSWORD)).expect("open");
        // Accept until nothing waits. Only the first record is already held, so it is accepted as Identical.
        let mut waiting: Vec<usize> = order.to_vec();
        while !waiting.is_empty() {
            let before = waiting.len();
            waiting.retain(|&index| {
                !matches!(
                    copy.accept_record_bytes(&chain[index]),
                    Ok(AcceptOutcome::Accepted) | Ok(AcceptOutcome::Identical)
                )
            });
            assert!(
                waiting.len() < before,
                "no progress: every remaining record is waiting"
            );
        }
        results.push(
            copy.hosts()
                .expect("hosts")
                .iter()
                .map(summary)
                .collect::<Vec<String>>(),
        );
    }
    assert!(results.windows(2).all(|pair| pair[0] == pair[1]));
    assert_eq!(results[0], vec![summary(&host_with(5, 24))]);
}

#[test]
fn a_record_cut_from_the_file_fails_the_header_mac() {
    // ADR 0011, D2 (amended 2026-11-30): the header MAC covers the record count. A file with its last record removed
    // and its count lowered is an integrity error, not a vault that silently lost its last edit.
    let dir = TestDir::new("cut-record");
    let path = dir.vault_path();
    let (mut vault, _code) =
        Vault::create_with_kdf(&path, secret(PASSWORD), floor()).expect("create");
    vault.put_host(host_with(1, 22)).expect("put");
    vault.put_host(host_with(2, 22)).expect("put");
    let file = file::parse(&file::read(&path).expect("read")).expect("parse");
    assert_eq!(file.records.len(), 2);

    let cut: Vec<&RecordEnvelope> = file.records[..1].iter().collect();
    fs::write(&path, file::encode(&file.header, &cut).expect("encode")).expect("write");
    drop(vault);
    assert!(matches!(
        Vault::open(&path, secret(PASSWORD)),
        Err(VaultError::Integrity)
    ));
}

#[test]
fn a_record_added_to_the_file_fails_the_header_mac() {
    let dir = TestDir::new("added-record");
    let path = dir.vault_path();
    let (mut vault, _code) =
        Vault::create_with_kdf(&path, secret(PASSWORD), floor()).expect("create");
    vault.put_host(host_with(1, 22)).expect("put");
    let file = file::parse(&file::read(&path).expect("read")).expect("parse");

    let extended: Vec<&RecordEnvelope> = vec![&file.records[0], &file.records[0]];
    fs::write(
        &path,
        file::encode(&file.header, &extended).expect("encode"),
    )
    .expect("write");
    drop(vault);
    assert!(matches!(
        Vault::open(&path, secret(PASSWORD)),
        Err(VaultError::Integrity)
    ));
}

#[test]
fn a_manifest_round_trips_and_a_vault_writes_one_until_it_lists_its_heads() {
    // ADR 0007, Manifest: the manifest lists the heads of every item, and a vault writes one when no manifest at the
    // newest sequence lists its heads (ADR 0011, D8: the sequence is a write precondition only).
    let dir = TestDir::new("manifest-round-trip");
    let path = dir.vault_path();
    let (mut vault, _code) =
        Vault::create_with_kdf(&path, secret(PASSWORD), floor()).expect("create");
    assert!(
        !vault.check_manifests(&[]).expect("check").write_due,
        "an empty vault writes no manifest"
    );
    vault.put_host(host_with(1, 22)).expect("put");
    vault.put_host(host_with(2, 22)).expect("put");
    let check = vault.check_manifests(&[]).expect("check");
    assert!(check.write_due, "items and no manifest: write one");
    assert_eq!(check.highest_sequence, None);

    let first = vault.seal_manifest(1).expect("seal");
    let check = vault
        .check_manifests(std::slice::from_ref(&first))
        .expect("check");
    assert_eq!(check.highest_sequence, Some(1));
    assert_eq!((check.pending, check.missing.len()), (0, 0));
    assert!(
        !check.write_due,
        "the newest manifest lists exactly these heads"
    );

    vault.put_host(host_with(3, 22)).expect("put");
    assert!(
        vault.check_manifests(&[first]).expect("check").write_due,
        "a new head makes the manifest stale"
    );
}

#[test]
fn a_manifest_of_a_later_epoch_is_pending_and_a_changed_one_is_an_integrity_error() {
    let dir = TestDir::new("manifest-tamper");
    let path = dir.vault_path();
    let (mut vault, _code) =
        Vault::create_with_kdf(&path, secret(PASSWORD), floor()).expect("create");
    vault.put_host(host_with(1, 22)).expect("put");
    let bytes = vault.seal_manifest(4).expect("seal");

    // The plain key_epoch is 4 bytes at the front. Epoch 1 is later than this pass's epoch 0: PENDING, not decrypted.
    let mut later = bytes.clone();
    later[..4].copy_from_slice(&1u32.to_be_bytes());
    let check = vault
        .check_manifests(&[later])
        .expect("a later epoch is not an error");
    assert_eq!((check.pending, check.missing.len()), (1, 0));
    assert_eq!(
        check.highest_sequence, None,
        "a PENDING sequence is not authenticated, so it does not count"
    );

    // The plain sequence is authenticated: a changed one fails the AEAD check.
    let mut resequenced = bytes.clone();
    resequenced[4..12].copy_from_slice(&5u64.to_be_bytes());
    let check = vault
        .check_manifests(&[resequenced])
        .expect("the check goes on");
    assert_eq!((check.refused, check.highest_sequence), (1, None));
    // So does a changed ciphertext byte.
    let mut flipped = bytes;
    let last = flipped.len() - 1;
    flipped[last] ^= 0x01;
    let check = vault
        .check_manifests(&[flipped])
        .expect("the check goes on");
    assert_eq!((check.refused, check.highest_sequence), (1, None));
}

#[test]
fn a_head_a_manifest_lists_and_the_vault_does_not_hold_is_missing() {
    // ADR 0007, Missing references: the second device has not received the record the manifest lists.
    let dir = TestDir::new("manifest-missing");
    let path_a = dir.vault_path();
    let (mut a, _code) =
        Vault::create_with_kdf(&path_a, secret(PASSWORD), floor()).expect("create");
    a.put_host(host_with(1, 22)).expect("put");
    let path_b = dir.other_path("b.bmv");
    fs::copy(&path_a, &path_b).expect("copy");
    let b = Vault::open(&path_b, secret(PASSWORD)).expect("open the copy");

    a.put_host(host_with(2, 22))
        .expect("a writes a record b lacks");
    let manifest = a.seal_manifest(2).expect("seal");
    let check = b.check_manifests(&[manifest]).expect("check");
    assert_eq!(check.missing.len(), 1, "one listed head is not held");
    assert_eq!(check.pending, 0);
}

#[test]
fn joining_from_a_folder_header_uses_the_recovery_code_and_the_joiners_writer() {
    // ADR 0011, D2 and D3: the joiner writes its successor under its own writer. Keeping the original writer would give two
    // leaves of one writer as soon as the original changed its password too.
    let dir = TestDir::new("join");
    let path_a = dir.vault_path();
    let (mut a, code) = Vault::create_with_kdf(&path_a, secret(PASSWORD), floor()).expect("create");
    a.put_host(host_with(1, 22)).expect("put");
    let (a_header_id, a_folder) = a.folder_header().expect("folder header");

    let path_b = dir.other_path("joined.bmv");
    let joiner = WriterId::from_bytes([0x42; 16]);
    let b = Vault::join_folder(
        &path_b,
        &[a_folder],
        secret(code.expose_secret()),
        secret("the joined device password"),
        joiner,
    )
    .expect("the join");
    assert_eq!(b.header.writer, joiner);
    assert_eq!(b.header.parents, vec![a_header_id]);
    assert!(
        b.hosts().expect("hosts").is_empty(),
        "the records come from a folder pass, not from the join"
    );
    drop(b);

    let reopened = Vault::open(&path_b, secret("the joined device password"))
        .expect("the new password opens the joined file");
    assert_eq!(reopened.header.writer, joiner);
}

#[test]
fn a_join_with_another_vaults_code_writes_no_file() {
    let dir = TestDir::new("join-wrong-code");
    let path_a = dir.vault_path();
    let (a, _code) = Vault::create_with_kdf(&path_a, secret(PASSWORD), floor()).expect("create");
    let (_a_id, a_folder) = a.folder_header().expect("folder header");
    let other = dir.other_path("other.bmv");
    let (_other, other_code) =
        Vault::create_with_kdf(&other, secret(PASSWORD), floor()).expect("create the other");

    let path_b = dir.other_path("joined.bmv");
    let refused = Vault::join_folder(
        &path_b,
        &[a_folder],
        secret(other_code.expose_secret()),
        secret("x"),
        WriterId::from_bytes([1; 16]),
    );
    assert!(matches!(refused, Err(VaultError::RecoveryInvalid)));
    assert!(!path_b.exists(), "a failed join leaves no file behind");
}

#[test]
fn a_header_whose_mac_fails_and_a_junk_file_are_refused_and_the_valid_one_joins() {
    let dir = TestDir::new("join-refused-header");
    let path_a = dir.vault_path();
    let (a, code) = Vault::create_with_kdf(&path_a, secret(PASSWORD), floor()).expect("create");
    let (_a_id, a_folder) = a.folder_header().expect("folder header");
    let path_b = dir.other_path("joined.bmv");

    // The writer is at 44..60 and the MAC covers it, so the recovery wrap still opens and the MAC refuses.
    let mut tampered = a_folder.clone();
    tampered[44] ^= 0x01;
    let refused = Vault::join_folder(
        &path_b,
        std::slice::from_ref(&tampered),
        secret(code.expose_secret()),
        secret("x"),
        WriterId::from_bytes([1; 16]),
    );
    assert!(matches!(refused, Err(VaultError::RecoveryInvalid)));
    assert!(!path_b.exists());

    let joined = Vault::join_folder(
        &path_b,
        &[b"not a header".to_vec(), tampered, a_folder],
        secret(code.expose_secret()),
        secret("x"),
        WriterId::from_bytes([1; 16]),
    );
    assert!(
        joined.is_ok(),
        "the valid header joins, past the junk and the tampered one"
    );
}

#[test]
fn a_join_names_every_leaf_it_verified_so_the_folder_has_one_leaf_after_it() {
    // ADR 0011, D3 rule 1: a header names every leaf its writer had seen. Two devices joined from one header, so the
    // folder holds two children of it. A third device that verified both must name both.
    let dir = TestDir::new("join-leaves");
    let path_a = dir.vault_path();
    let (a, code) = Vault::create_with_kdf(&path_a, secret(PASSWORD), floor()).expect("create");
    let (_a_id, a_folder) = a.folder_header().expect("folder header");

    let path_b = dir.other_path("b.bmv");
    let b = Vault::join_folder(
        &path_b,
        std::slice::from_ref(&a_folder),
        secret(code.expose_secret()),
        secret("b password"),
        WriterId::from_bytes([0xB0; 16]),
    )
    .expect("b joins");
    let (b_id, b_folder) = b.folder_header().expect("b's folder header");
    let path_c = dir.other_path("c.bmv");
    let c = Vault::join_folder(
        &path_c,
        std::slice::from_ref(&a_folder),
        secret(code.expose_secret()),
        secret("c password"),
        WriterId::from_bytes([0xC0; 16]),
    )
    .expect("c joins");
    let (c_id, c_folder) = c.folder_header().expect("c's folder header");

    let path_d = dir.other_path("d.bmv");
    let d = Vault::join_folder(
        &path_d,
        &[a_folder, b_folder, c_folder],
        secret(code.expose_secret()),
        secret("d password"),
        WriterId::from_bytes([0xD0; 16]),
    )
    .expect("d joins");
    let mut leaves = vec![b_id, c_id];
    leaves.sort();
    assert_eq!(d.header.parents, leaves, "d names both leaves it verified");
}

#[test]
fn a_join_onto_an_existing_file_is_refused_and_the_file_is_untouched() {
    let dir = TestDir::new("join-occupied");
    let path_a = dir.vault_path();
    let (a, code) = Vault::create_with_kdf(&path_a, secret(PASSWORD), floor()).expect("create");
    let (_id, a_folder) = a.folder_header().expect("folder header");
    let occupied = dir.other_path("occupied.bmv");
    fs::write(&occupied, b"someone else's file").expect("write");
    let refused = Vault::join_folder(
        &occupied,
        &[a_folder],
        secret(code.expose_secret()),
        secret("x"),
        WriterId::from_bytes([1; 16]),
    );
    assert!(matches!(refused, Err(VaultError::AlreadyExists)));
    assert_eq!(fs::read(&occupied).expect("read"), b"someone else's file");
}

#[test]
fn a_damaged_manifest_is_refused_and_the_check_goes_on_with_the_others() {
    // ADR 0007, Integrity: one damaged file in the folder is refused, and it does not stop the others.
    let dir = TestDir::new("manifest-damaged");
    let path = dir.vault_path();
    let (mut vault, _code) =
        Vault::create_with_kdf(&path, secret(PASSWORD), floor()).expect("create");
    vault.put_host(host_with(1, 22)).expect("put");
    let good = vault.seal_manifest(3).expect("seal");
    let truncated = good[..10].to_vec();
    let mut flipped = good.clone();
    let last = flipped.len() - 1;
    flipped[last] ^= 0x01;

    let check = vault
        .check_manifests(&[truncated, flipped, good])
        .expect("the check goes on");
    assert_eq!(check.refused, 2);
    assert_eq!(check.highest_sequence, Some(3), "the verified one counts");
    assert!(!check.write_due, "its heads are listed");
}

#[test]
fn a_damaged_record_is_an_integrity_error_even_when_its_parent_is_missing() {
    // ADR 0007, Verification: a record must verify before its parents are considered. A damaged record that waits for a
    // parent would hide the damage. The intact record waits.
    let dir = TestDir::new("accept-damaged");
    let path_a = dir.vault_path();
    let (_empty, _code) =
        Vault::create_with_kdf(&path_a, secret(PASSWORD), floor()).expect("create");
    let path_b = dir.other_path("b.bmv");
    fs::copy(&path_a, &path_b).expect("copy");
    let mut b = Vault::open(&path_b, secret(PASSWORD)).expect("open the copy");
    b.put_host(host_with(1, 22)).expect("the first record");
    b.put_host(host_with(1, 2222))
        .expect("an update, a child of the first record");
    let child = b.record_bytes().expect("bytes").pop().expect("a record").1;

    let mut damaged = child.clone();
    let last = damaged.len() - 1;
    damaged[last] ^= 0x01;
    drop(_empty);
    let mut a = Vault::open(&path_a, secret(PASSWORD)).expect("open the empty vault");
    assert!(matches!(
        a.accept_record_bytes(&damaged),
        Err(VaultError::Integrity)
    ));
    assert_eq!(
        a.accept_record_bytes(&child).expect("the intact record"),
        AcceptOutcome::Pending
    );
}

#[test]
fn a_restore_in_a_folder_names_every_leaf_the_folder_shows() {
    // ADR 0011, D3 rule 1: two devices restored from one header, so the folder holds two children of it. A device that
    // restores with both in view names both, and the fork is closed by its successor. A restore without the folder names
    // only its own header, which the test above covers.
    let dir = TestDir::new("restore-leaves");
    let path_a = dir.vault_path();
    let (a, code) = Vault::create_with_kdf(&path_a, secret(PASSWORD), floor()).expect("create");
    let (_a_id, a_folder) = a.folder_header().expect("folder header");

    let path_b = dir.other_path("b.bmv");
    fs::copy(&path_a, &path_b).expect("copy");
    let b = Vault::restore(
        &path_b,
        secret(code.expose_secret()),
        secret("b password"),
        WriterId::from_bytes([0xB0; 16]),
    )
    .expect("b restores");
    let (b_id, b_folder) = b.folder_header().expect("b's folder header");

    let path_d = dir.other_path("d.bmv");
    fs::copy(&path_a, &path_d).expect("copy");
    let d = Vault::restore(
        &path_d,
        secret(code.expose_secret()),
        secret("d password"),
        WriterId::from_bytes([0xD0; 16]),
    )
    .expect("d restores");
    let (d_id, d_folder) = d.folder_header().expect("d's folder header");

    let path_c = dir.other_path("c.bmv");
    fs::copy(&path_a, &path_c).expect("copy");
    let c = Vault::restore_with_folder_headers(
        &path_c,
        &[a_folder, b_folder, d_folder],
        secret(code.expose_secret()),
        secret("c password"),
        WriterId::from_bytes([0xC0; 16]),
    )
    .expect("c restores in the folder");
    let mut leaves = vec![b_id, d_id];
    leaves.sort();
    assert_eq!(c.header.parents, leaves, "c names both leaves it saw");
    assert_eq!(c.header.writer, WriterId::from_bytes([0xC0; 16]));
}

#[test]
fn the_heads_a_manifest_lists_are_the_heads_of_the_merge_definition_on_forked_histories() {
    // CLAUDE.md rule 3: the heads that the index keeps, and that manifests seal, follow the definition of `merge::heads`. The
    // histories fork: two devices update the same items, and one device accepts the other's records.
    let mut rng = Rng(0x5EED_0001);
    for round in 0..3 {
        let dir = TestDir::new(&format!("heads-property-{round}"));
        let path_a = dir.vault_path();
        let (mut a, _code) =
            Vault::create_with_kdf(&path_a, secret(PASSWORD), floor()).expect("create");
        for seed in 1..=3u8 {
            a.put_host(host_with(seed, 22)).expect("a's first records");
        }
        let path_b = dir.other_path("b.bmv");
        fs::copy(&path_a, &path_b).expect("copy");
        let mut b = Vault::open(&path_b, secret(PASSWORD)).expect("open the copy");
        for _ in 0..4 {
            let seed = 1 + rng.below(3) as u8;
            b.put_host(host_with(seed, 2222 + rng.below(100) as u16))
                .expect("b updates an item");
        }
        for _ in 0..3 {
            let seed = 1 + rng.below(3) as u8;
            a.put_host(host_with(seed, 3333 + rng.below(100) as u16))
                .expect("a updates the same items, so they fork");
        }
        for (_, bytes) in b.record_bytes().expect("b's records") {
            a.accept_record_bytes(&bytes).expect("a accepts b's record");
        }

        let entries = a.manifest_entries();
        assert!(
            entries.iter().any(|(_, heads)| heads.len() > 1),
            "the history forks, so an item has two heads"
        );
        for (item_id, heads) in &entries {
            let payloads: Vec<Payload> = a
                .records
                .iter()
                .filter_map(|envelope| {
                    index::open_record(&a.vault_key, &a.header.vault_id, envelope).ok()
                })
                .filter(|payload| payload.item_id == *item_id)
                .collect();
            let mut merged =
                crate::merge::heads(*item_id, &payloads).expect("the merge definition");
            merged.sort_by_key(|id| id.0);
            assert_eq!(
                heads, &merged,
                "round {round}: the index heads are the merge heads"
            );
        }
    }
}

/// A record of item `item` with no parent, holding a host on `port`. Two of them with different ports are a fork.
fn root_of(item: u8, record_id: RecordId, port: u16) -> Payload {
    Payload {
        record_id,
        item_id: ItemId([item; 16]),
        item_type: ItemType::Host,
        parents: Vec::new(),
        revision: 1,
        body: Body::Item(Item::Host(host_with(item, port))),
    }
}

/// A deletion of item `item` with no parent.
fn tombstone_of(item: u8, record_id: RecordId) -> Payload {
    Payload {
        record_id,
        item_id: ItemId([item; 16]),
        item_type: ItemType::Host,
        parents: Vec::new(),
        revision: 1,
        body: Body::Tombstone,
    }
}

/// The port of a host head, for the assertions.
fn port_of(head: &ForkHead) -> u16 {
    match &head.body {
        Body::Item(Item::Host(host)) => host.port,
        _ => panic!("the head is not a host"),
    }
}

/// Writes a file that holds the records of `vault` and `extra`, and returns its bytes. The bytes are not opened here.
fn write_with(vault: &Vault, path: &Path, extra: &[Payload]) -> Vec<u8> {
    let sealed: Vec<RecordEnvelope> = extra
        .iter()
        .map(|payload| vault.seal_payload(payload).expect("seal"))
        .collect();
    let mut records: Vec<&RecordEnvelope> = vault.records.iter().collect();
    records.extend(sealed.iter());
    let bytes = sealed_file(vault, &records);
    fs::write(path, &bytes).expect("write the file");
    bytes
}

/// Fisher-Yates over the test's own generator. The order of the shown heads must not change the result.
fn shuffle<T>(items: &mut [T], rng: &mut Rng) {
    for index in (1..items.len()).rev() {
        items.swap(index, rng.below(index + 1));
    }
}

#[test]
fn fork_heads_returns_each_head_with_its_body() {
    let dir = TestDir::new("fork-heads");
    let path = dir.vault_path();
    let (vault, _code) = Vault::create_with_kdf(&path, secret(PASSWORD), floor()).expect("create");
    let key = copy_key(&vault.vault_key);
    let bytes = write_with(
        &vault,
        &path,
        &[
            root_of(5, RecordId([0xF1; 16]), 22),
            root_of(5, RecordId([0xF2; 16]), 23),
        ],
    );

    drop(vault);
    let reopened = load_bytes(&path, &bytes, &key).expect("a fork with different bodies opens");
    let heads = reopened
        .fork_heads(ItemId([5; 16]))
        .expect("the item is forked");
    let ids: Vec<RecordId> = heads.iter().map(|head| head.record_id).collect();
    assert_eq!(
        ids,
        vec![RecordId([0xF1; 16]), RecordId([0xF2; 16])],
        "the heads come in record id order"
    );
    let ports: Vec<u16> = heads.iter().map(port_of).collect();
    assert_eq!(ports, vec![22, 23], "each head carries its own body");
    assert!(heads.iter().all(|head| !head.is_tombstone()));
    assert_eq!(
        reopened.forked_items(),
        vec![ForkedItem {
            item_id: ItemId([5; 16]),
            item_type: ItemType::Host,
        }]
    );
    assert_eq!(
        reopened.fork_heads(ItemId([9; 16])).err(),
        Some(VaultError::NotFound),
        "an unknown item has no heads"
    );
}

#[test]
fn resolve_fork_closes_the_fork_with_the_chosen_body() {
    let dir = TestDir::new("fork-resolve");
    let path = dir.vault_path();
    let (vault, _code) = Vault::create_with_kdf(&path, secret(PASSWORD), floor()).expect("create");
    let key = copy_key(&vault.vault_key);
    let bytes = write_with(
        &vault,
        &path,
        &[
            root_of(5, RecordId([0xF1; 16]), 22),
            root_of(5, RecordId([0xF2; 16]), 23),
        ],
    );
    drop(vault);
    let mut forked = load_bytes(&path, &bytes, &key).expect("the fork opens");
    let heads = forked.fork_heads(ItemId([5; 16])).expect("forked");
    let seen: Vec<RecordId> = heads.iter().map(|head| head.record_id).collect();
    let chosen = heads
        .iter()
        .find(|head| port_of(head) == 23)
        .expect("the head on port 23")
        .record_id;

    forked
        .resolve_fork(ItemId([5; 16]), &seen, chosen)
        .expect("the shown heads resolve");
    assert!(forked.forked_items().is_empty(), "the fork is closed");
    assert_eq!(
        forked.get_host(ItemId([5; 16])).expect("reads").port,
        23,
        "the item reads with the chosen body"
    );
    assert_eq!(forked.revision(ItemId([5; 16])).expect("revision"), 2);

    let on_disk = file::parse(&fs::read(&path).expect("read")).expect("parse");
    assert_eq!(on_disk.records.len(), 3, "one resolution record is written");
    let resolution = &on_disk.records[2];
    assert_eq!(
        resolution.parents, seen,
        "the resolution lists every shown head, in byte order"
    );
    assert_eq!(resolution.revision, 2, "one above the largest head");

    drop(forked);
    let reopened =
        load_bytes(&path, &fs::read(&path).expect("read"), &key).expect("the resolved file opens");
    assert_eq!(reopened.get_host(ItemId([5; 16])).expect("reads").port, 23);
    assert!(reopened.forked_items().is_empty());
}

#[test]
fn a_stale_seen_set_is_fork_changed_and_leaves_the_file_byte_identical() {
    let dir = TestDir::new("fork-stale");
    let path = dir.vault_path();
    let (vault, _code) = Vault::create_with_kdf(&path, secret(PASSWORD), floor()).expect("create");
    let key = copy_key(&vault.vault_key);
    let bytes = write_with(
        &vault,
        &path,
        &[
            root_of(5, RecordId([0xF1; 16]), 22),
            root_of(5, RecordId([0xF2; 16]), 23),
        ],
    );
    drop(vault);
    let mut forked = load_bytes(&path, &bytes, &key).expect("the fork opens");
    let seen: Vec<RecordId> = forked
        .fork_heads(ItemId([5; 16]))
        .expect("forked")
        .iter()
        .map(|head| head.record_id)
        .collect();
    let before = fs::read(&path).expect("read");

    // One head the user never saw is in the set, and one head the user saw is missing.
    let missing_one = vec![seen[0]];
    let extra_one = vec![seen[0], seen[1], RecordId([0xE9; 16])];
    for stale in [missing_one, extra_one] {
        assert_eq!(
            forked.resolve_fork(ItemId([5; 16]), &stale, seen[0]).err(),
            Some(VaultError::ForkChanged)
        );
        assert_eq!(
            fs::read(&path).expect("read"),
            before,
            "a stale resolution writes nothing"
        );
    }
    assert_eq!(
        forked.forked_items().len(),
        1,
        "the fork is still open for the caller to show again"
    );
}

#[test]
fn a_chosen_head_that_was_not_seen_is_refused_and_writes_nothing() {
    let dir = TestDir::new("fork-unseen");
    let path = dir.vault_path();
    let (vault, _code) = Vault::create_with_kdf(&path, secret(PASSWORD), floor()).expect("create");
    let key = copy_key(&vault.vault_key);
    let bytes = write_with(
        &vault,
        &path,
        &[
            root_of(5, RecordId([0xF1; 16]), 22),
            root_of(5, RecordId([0xF2; 16]), 23),
        ],
    );
    drop(vault);
    let mut forked = load_bytes(&path, &bytes, &key).expect("the fork opens");
    let seen = vec![RecordId([0xF1; 16]), RecordId([0xF2; 16])];

    assert_eq!(
        forked
            .resolve_fork(ItemId([5; 16]), &seen, RecordId([0xE7; 16]))
            .err(),
        Some(VaultError::HeadNotSeen),
        "a head outside the shown set is refused"
    );
    assert_eq!(
        fs::read(&path).expect("read"),
        bytes,
        "a refused choice writes nothing"
    );
    assert_eq!(forked.forked_items().len(), 1);
}

#[test]
fn a_tombstone_chosen_head_deletes_the_item() {
    let dir = TestDir::new("fork-tombstone");
    let path = dir.vault_path();
    let (vault, _code) = Vault::create_with_kdf(&path, secret(PASSWORD), floor()).expect("create");
    let key = copy_key(&vault.vault_key);
    let bytes = write_with(
        &vault,
        &path,
        &[
            root_of(5, RecordId([0xF1; 16]), 22),
            tombstone_of(5, RecordId([0xF2; 16])),
        ],
    );
    drop(vault);
    let mut forked = load_bytes(&path, &bytes, &key).expect("a live body and a deletion fork");
    let heads = forked.fork_heads(ItemId([5; 16])).expect("forked");
    assert_eq!(
        heads.iter().filter(|head| head.is_tombstone()).count(),
        1,
        "one head is the deletion"
    );
    let seen: Vec<RecordId> = heads.iter().map(|head| head.record_id).collect();

    forked
        .resolve_fork(ItemId([5; 16]), &seen, RecordId([0xF2; 16]))
        .expect("the deletion is chosen");
    assert_eq!(
        forked.get_host(ItemId([5; 16])).err(),
        Some(VaultError::NotFound),
        "the item is deleted"
    );
    assert!(forked.hosts().expect("hosts").is_empty());
    assert!(forked.forked_items().is_empty());

    drop(forked);
    let reopened = load_bytes(&path, &fs::read(&path).expect("read"), &key).expect("reopens");
    assert!(reopened.hosts().expect("hosts").is_empty());
}

#[test]
fn equal_heads_of_one_item_are_not_a_fork_beside_a_real_one() {
    // Item 5 has two heads with equal bodies, which are one version. Item 6 has two heads with different bodies, which
    // are a fork. Opening writes nothing, and the fork calls refuse the item that is not a fork.
    let dir = TestDir::new("fork-identical-other");
    let path = dir.vault_path();
    let (vault, _code) = Vault::create_with_kdf(&path, secret(PASSWORD), floor()).expect("create");
    let key = copy_key(&vault.vault_key);
    let bytes = write_with(
        &vault,
        &path,
        &[
            root_of(5, RecordId([0xA1; 16]), 22),
            root_of(5, RecordId([0xA2; 16]), 22),
            root_of(6, RecordId([0xB1; 16]), 22),
            root_of(6, RecordId([0xB2; 16]), 23),
        ],
    );
    drop(vault);
    let mut vault = load_bytes(&path, &bytes, &key).expect("the file opens");
    assert_eq!(
        fs::read(&path).expect("read"),
        bytes,
        "opening writes nothing"
    );
    assert_eq!(vault.records.len(), 4, "no record is added on open");
    assert_eq!(
        vault.forked_items(),
        vec![ForkedItem {
            item_id: ItemId([6; 16]),
            item_type: ItemType::Host,
        }],
        "only the item with different bodies is forked"
    );
    assert_eq!(
        vault.fork_heads(ItemId([5; 16])).err(),
        Some(VaultError::NotForked),
        "equal heads have no fork to choose from"
    );
    assert_eq!(
        vault
            .resolve_fork(
                ItemId([5; 16]),
                &[RecordId([0xA1; 16]), RecordId([0xA2; 16])],
                RecordId([0xA1; 16]),
            )
            .err(),
        Some(VaultError::NotForked)
    );
    assert_eq!(
        fs::read(&path).expect("read"),
        bytes,
        "the refused choice writes nothing"
    );
}

#[test]
fn fork_calls_refuse_an_item_with_no_fork_and_an_unknown_item() {
    let dir = TestDir::new("fork-not-forked");
    let path = dir.vault_path();
    let (mut vault, _code) =
        Vault::create_with_kdf(&path, secret(PASSWORD), floor()).expect("create");
    vault.put_host(host_with(5, 22)).expect("put");
    let head = vault.records[0].record_id;
    let before = fs::read(&path).expect("read");

    assert_eq!(
        vault.fork_heads(ItemId([5; 16])).err(),
        Some(VaultError::NotForked)
    );
    assert_eq!(
        vault.resolve_fork(ItemId([5; 16]), &[head], head).err(),
        Some(VaultError::NotForked),
        "one head is no fork"
    );
    assert_eq!(
        vault.resolve_fork(ItemId([9; 16]), &[head], head).err(),
        Some(VaultError::NotFound)
    );
    assert_eq!(fs::read(&path).expect("read"), before, "nothing is written");
}

#[test]
fn a_resolution_that_arrives_before_its_parent_waits_as_pending() {
    let dir = TestDir::new("fork-pending");
    let path = dir.vault_path();
    let (mut vault, _code) =
        Vault::create_with_kdf(&path, secret(PASSWORD), floor()).expect("create");
    let key = copy_key(&vault.vault_key);
    vault.put_host(host_with(5, 22)).expect("put");
    let base = vault.records[0].record_id;

    // Device C holds only the base record, and device A forks the item with a second head and resolves it.
    let base_records: Vec<&RecordEnvelope> = vault.records.iter().collect();
    let c_bytes = sealed_file(&vault, &base_records);
    let c_path = dir.other_path("device-c.bmv");
    fs::write(&c_path, &c_bytes).expect("write device C");
    let mut device_c = load_bytes(&c_path, &c_bytes, &key).expect("device C opens");
    assert_eq!(device_c.records.len(), 1);
    assert_eq!(device_c.records[0].record_id, base);

    let bytes = write_with(&vault, &path, &[root_of(5, RecordId([0xF1; 16]), 23)]);
    drop(vault);
    let mut device_a = load_bytes(&path, &bytes, &key).expect("device A's fork opens");
    let seen: Vec<RecordId> = device_a
        .fork_heads(ItemId([5; 16]))
        .expect("forked")
        .iter()
        .map(|head| head.record_id)
        .collect();
    device_a
        .resolve_fork(ItemId([5; 16]), &seen, RecordId([0xF1; 16]))
        .expect("device A resolves");
    let records = device_a.record_bytes().expect("records");
    let (_, h1_bytes) = &records[1];
    let (_, resolution_bytes) = &records[2];

    assert_eq!(
        device_c
            .accept_record_bytes(resolution_bytes)
            .expect("accepted"),
        AcceptOutcome::Pending,
        "the resolution waits for its parent on device C"
    );
    assert_eq!(
        device_c.accept_record_bytes(h1_bytes).expect("accepted"),
        AcceptOutcome::Accepted
    );
    assert_eq!(
        device_c
            .accept_record_bytes(resolution_bytes)
            .expect("accepted"),
        AcceptOutcome::Accepted,
        "with its parents held, the resolution applies"
    );
    assert!(device_c.forked_items().is_empty());
    assert_eq!(device_c.get_host(ItemId([5; 16])).expect("reads").port, 23);
}

#[test]
fn resolving_a_fork_follows_its_definition_for_each_shape() {
    // Forks of 2 to 4 heads with different bodies. Each case shows the heads in a shuffled order, and then chooses
    // one. A stale set is refused before any write, and the full set resolves to the chosen body.
    let dir = TestDir::new("fork-resolve-shapes");
    let path = dir.vault_path();
    let (vault, _code) = Vault::create_with_kdf(&path, secret(PASSWORD), floor()).expect("create");
    let key = copy_key(&vault.vault_key);

    for case in 0..30_u8 {
        let mut rng = Rng(u64::from(case) + 1);
        let count = 2 + usize::from(case % 3);
        let roots: Vec<Payload> = (0..count)
            .map(|index| {
                // Each head has its own port band, so the bodies always differ and the fork stays open.
                let port = u16::try_from(index).expect("small") * 1000
                    + u16::try_from(rng.below(1000)).expect("below 1000");
                root_of(5, RecordId(rng.bytes::<16>()), port)
            })
            .collect();
        let case_path = dir.other_path(&format!("case-{case}.bmv"));
        let bytes = write_with(&vault, &case_path, &roots);
        let mut case_vault = load_bytes(&case_path, &bytes, &key).expect("the fork opens");

        let heads = case_vault.fork_heads(ItemId([5; 16])).expect("forked");
        assert_eq!(heads.len(), count, "case {case}: every root is a head");
        let mut seen: Vec<RecordId> = heads.iter().map(|head| head.record_id).collect();
        shuffle(&mut seen, &mut rng);
        let chosen = seen[rng.below(count)];
        let expected_port = heads
            .iter()
            .find(|head| head.record_id == chosen)
            .map(port_of)
            .expect("the chosen head is one of the heads");

        let before = fs::read(&case_path).expect("read");
        let stale = seen[1..].to_vec();
        assert_eq!(
            case_vault
                .resolve_fork(ItemId([5; 16]), &stale, chosen)
                .err(),
            Some(VaultError::ForkChanged),
            "case {case}: a set that misses a head is stale"
        );
        assert_eq!(
            fs::read(&case_path).expect("read"),
            before,
            "case {case}: nothing written"
        );

        let before_records = case_vault.record_bytes().expect("records");
        case_vault
            .resolve_fork(ItemId([5; 16]), &seen, chosen)
            .expect("the full shown set resolves");
        assert!(case_vault.forked_items().is_empty(), "case {case}: closed");
        assert_eq!(
            case_vault.get_host(ItemId([5; 16])).expect("reads").port,
            expected_port,
            "case {case}: the chosen body"
        );

        let on_disk_bytes = fs::read(&case_path).expect("read");
        let on_disk = file::parse(&on_disk_bytes).expect("parse");
        assert_eq!(on_disk.records.len(), count + 1, "case {case}: one record");
        let resolution = on_disk.records.last().expect("the resolution");
        let mut sorted = seen.clone();
        sorted.sort_by_key(|id| id.0);
        assert_eq!(
            resolution.parents, sorted,
            "case {case}: all heads, in byte order"
        );
        assert_eq!(resolution.revision, 2, "case {case}: one above the heads");
        let after_records = case_vault.record_bytes().expect("records");
        assert_eq!(&after_records[..count], before_records.as_slice());

        drop(case_vault);
        let reopened =
            load_bytes(&case_path, &on_disk_bytes, &key).expect("the resolved file opens");
        assert_eq!(
            reopened.get_host(ItemId([5; 16])).expect("reads").port,
            expected_port,
            "case {case}: the reopened vault reads the chosen body"
        );
    }
}

#[test]
fn a_second_handle_to_an_open_vault_is_refused_and_writes_nothing() {
    // Two handles would rewrite the file from different records, so the second one must not open while the first
    // lives. The refusal reads the file but changes nothing, and the records of the first handle survive.
    let dir = TestDir::new("lock-second-handle");
    let path = dir.vault_path();
    let (mut first, code) =
        Vault::create_with_kdf(&path, secret(PASSWORD), floor()).expect("create");
    first
        .put_host(host_with(1, 22))
        .expect("write through the first handle");
    let before = fs::read(&path).expect("read the file");

    assert_eq!(
        Vault::open(&path, secret(PASSWORD)).err(),
        Some(VaultError::Busy)
    );
    assert_eq!(
        Vault::restore(
            &path,
            secret(code.expose_secret()),
            secret("new password"),
            new_writer().expect("writer"),
        )
        .err(),
        Some(VaultError::Busy)
    );
    assert_eq!(fs::read(&path).expect("read the file"), before);

    first.lock();
    let reopened =
        Vault::open(&path, secret(PASSWORD)).expect("open once the first handle is gone");
    assert_eq!(reopened.hosts().expect("hosts").len(), 1);
}

#[test]
fn the_lock_is_released_when_the_vault_is_locked_and_the_lock_file_stays() {
    let dir = TestDir::new("lock-release");
    let path = dir.vault_path();
    let (vault, _code) = Vault::create_with_kdf(&path, secret(PASSWORD), floor()).expect("create");
    vault.lock();
    // A second lock and open cycle works, so the lock file is reused and never removed.
    let again = Vault::open(&path, secret(PASSWORD)).expect("open after lock");
    again.lock();
    assert!(path.with_file_name(".vault.bmv.lock").exists());
}

#[test]
fn a_fork_is_marked_exactly_when_the_heads_hold_different_bodies() {
    // A seeded property of the index (ADR 0012, CLAUDE.md rule 3): for every set of heads of one item, the item is
    // marked forked exactly when two heads hold different bodies. Each case is a file with only the heads, so no
    // Argon2id run is needed.
    let dir = TestDir::new("fork-property");
    let (vault, _code) =
        Vault::create_with_kdf(&dir.vault_path(), secret(PASSWORD), floor()).expect("create");
    let key = copy_key(&vault.vault_key);
    for case in 0..128_u64 {
        let mut rng = Rng(case + 1);
        let count = 2 + rng.below(3);
        let choices = 1 + rng.below(3);
        let mut drawn: Vec<u16> = Vec::new();
        let roots: Vec<Payload> = (0..count)
            .map(|_| {
                let port = 22 + u16::try_from(rng.below(choices)).expect("small");
                drawn.push(port);
                root_of(5, RecordId(rng.bytes::<16>()), port)
            })
            .collect();
        let mut ports = drawn;
        ports.sort_unstable();
        ports.dedup();
        let case_path = dir.other_path(&format!("property-{case}.bmv"));
        let bytes = write_with(&vault, &case_path, &roots);

        let opened = load_bytes(&case_path, &bytes, &key).expect("the heads open");
        assert_eq!(
            !opened.forked_items().is_empty(),
            ports.len() > 1,
            "case {case}: {count} heads with {} distinct bodies",
            ports.len()
        );
    }
}
