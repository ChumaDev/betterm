//! Hand-written binary encoding of the decrypted payload (ADR 0007, Record format).
//!
//! Every integer is big-endian and fixed-width. Strings and byte fields carry a u32 length. No serde
//! crate touches this encoding, so a secret field never reaches a generic serializer (CLAUDE.md rule 4).
//!
//! The encoder reads secret fields through `expose_secret`, and only here (CLAUDE.md rule 11). The
//! encoded bytes hold plaintext secrets, so they are returned in a `Zeroizing` buffer. Reallocation
//! while the buffer grows can leave earlier copies in freed memory; `SecretString::new` documents the
//! same limit.

use betterm_secret::{SecretBytes, SecretString};
use betterm_sync::RecordId;
use zeroize::Zeroizing;

use crate::{
    Body, Group, Host, HostAuth, Item, ItemId, ItemType, KnownHost, Payload, SshKey, VaultError,
};

const ID_LEN: usize = 16;

/// Body tag of an item body.
const BODY_ITEM: u8 = 0;
/// Body tag of a deletion.
const BODY_TOMBSTONE: u8 = 1;

const AUTH_PROMPT: u8 = 0;
const AUTH_PASSWORD: u8 = 1;
const AUTH_AGENT: u8 = 2;
/// Auth tag of a key login: the 16-byte id of the `SshKey` record that holds the key.
const AUTH_KEY: u8 = 3;

/// Presence tag of an optional field that is absent. It is followed by nothing.
const OPTIONAL_ABSENT: u8 = 0;
/// Presence tag of an optional field that is present. The field follows it.
const OPTIONAL_PRESENT: u8 = 1;

/// Encodes a payload. The item types with an encoding in this pass are Group, Host, SshKey and KnownHost.
///
/// # Errors
///
/// Returns [`VaultError::NotImplemented`] for any other item type, and [`VaultError::Integrity`] when
/// the body does not belong to the payload's item id or item type.
pub(crate) fn encode_payload(payload: &Payload) -> Result<Zeroizing<Vec<u8>>, VaultError> {
    let mut writer = Writer::new();
    writer.raw(&payload.item_id.0);
    writer.u8(payload.item_type.as_byte());
    writer.raw(&payload.record_id.0);
    writer.u64(payload.revision);
    writer.count(payload.parents.len())?;
    for parent in &payload.parents {
        writer.raw(&parent.0);
    }
    match &payload.body {
        Body::Tombstone => writer.u8(BODY_TOMBSTONE),
        Body::Item(item) => {
            if item.id() != payload.item_id || item.item_type() != payload.item_type {
                return Err(VaultError::Integrity);
            }
            writer.u8(BODY_ITEM);
            encode_item(&mut writer, item)?;
        }
    }
    Ok(Zeroizing::new(writer.finish()))
}

/// Decodes a payload. The caller checks it against the envelope (`Payload::check_against`).
///
/// # Errors
///
/// Returns [`VaultError::Format`] for any byte sequence that is not a valid payload.
pub(crate) fn decode_payload(bytes: &[u8]) -> Result<Payload, VaultError> {
    let mut reader = Reader::new(bytes);
    let item_id = ItemId(reader.array::<ID_LEN>()?);
    let item_type = ItemType::from_byte(reader.u8()?).ok_or(VaultError::Format)?;
    let record_id = RecordId(reader.array::<ID_LEN>()?);
    let revision = reader.u64()?;
    let parent_count = reader.u32()?;
    let mut parents = Vec::new();
    for _ in 0..parent_count {
        parents.push(RecordId(reader.array::<ID_LEN>()?));
    }
    let body = match reader.u8()? {
        BODY_TOMBSTONE => Body::Tombstone,
        BODY_ITEM => Body::Item(decode_item(&mut reader, item_type)?),
        _ => return Err(VaultError::Format),
    };
    reader.finish()?;
    Ok(Payload {
        record_id,
        item_id,
        item_type,
        parents,
        revision,
        body,
    })
}

fn encode_item(writer: &mut Writer, item: &Item) -> Result<(), VaultError> {
    match item {
        Item::Group(group) => encode_group(writer, group),
        Item::Host(host) => encode_host(writer, host),
        Item::SshKey(key) => encode_ssh_key(writer, key),
        Item::KnownHost(known) => encode_known_host(writer, known),
        _ => Err(VaultError::NotImplemented),
    }
}

fn decode_item(reader: &mut Reader<'_>, item_type: ItemType) -> Result<Item, VaultError> {
    match item_type {
        ItemType::Group => Ok(Item::Group(decode_group(reader)?)),
        ItemType::Host => Ok(Item::Host(decode_host(reader)?)),
        ItemType::SshKey => Ok(Item::SshKey(decode_ssh_key(reader)?)),
        ItemType::KnownHost => Ok(Item::KnownHost(decode_known_host(reader)?)),
        _ => Err(VaultError::Format),
    }
}

fn encode_group(writer: &mut Writer, group: &Group) -> Result<(), VaultError> {
    writer.raw(&group.id.0);
    writer.text(&group.name)
}

fn decode_group(reader: &mut Reader<'_>) -> Result<Group, VaultError> {
    let id = ItemId(reader.array::<ID_LEN>()?);
    let name = reader.text()?;
    Ok(Group { id, name })
}

/// Writes the id, the name, and the PEM bytes as length-prefixed fields, then the optional passphrase behind its
/// presence tag. The PEM bytes and the passphrase are read through `expose_secret` here alone (CLAUDE.md rule 11).
fn encode_ssh_key(writer: &mut Writer, key: &SshKey) -> Result<(), VaultError> {
    writer.raw(&key.id.0);
    writer.text(&key.name)?;
    writer.bytes(key.pem.expose_secret())?;
    match &key.passphrase {
        Some(passphrase) => {
            writer.u8(OPTIONAL_PRESENT);
            writer.bytes(passphrase.expose_secret().as_bytes())
        }
        None => {
            writer.u8(OPTIONAL_ABSENT);
            Ok(())
        }
    }
}

fn decode_ssh_key(reader: &mut Reader<'_>) -> Result<SshKey, VaultError> {
    let id = ItemId(reader.array::<ID_LEN>()?);
    let name = reader.text()?;
    let pem = SecretBytes::new(reader.bytes()?.to_vec());
    let passphrase = match reader.u8()? {
        OPTIONAL_ABSENT => None,
        OPTIONAL_PRESENT => Some(secret_text(reader.bytes()?)?),
        _ => return Err(VaultError::Format),
    };
    Ok(SshKey {
        id,
        name,
        pem,
        passphrase,
    })
}

fn encode_host(writer: &mut Writer, host: &Host) -> Result<(), VaultError> {
    writer.raw(&host.id.0);
    writer.text(&host.name)?;
    writer.opt_id(host.group);
    writer.text(&host.hostname)?;
    writer.u16(host.port);
    writer.opt_text(host.username.as_deref())?;
    writer.count(host.tags.len())?;
    for tag in &host.tags {
        writer.text(tag)?;
    }
    match &host.auth {
        HostAuth::Prompt => writer.u8(AUTH_PROMPT),
        HostAuth::Password(secret) => {
            writer.u8(AUTH_PASSWORD);
            writer.bytes(secret.expose_secret().as_bytes())?;
        }
        HostAuth::Agent => writer.u8(AUTH_AGENT),
        HostAuth::Key(key) => {
            writer.u8(AUTH_KEY);
            writer.raw(&key.0);
        }
    }
    Ok(())
}

fn decode_host(reader: &mut Reader<'_>) -> Result<Host, VaultError> {
    let id = ItemId(reader.array::<ID_LEN>()?);
    let name = reader.text()?;
    let group = reader.opt_id()?;
    let hostname = reader.text()?;
    let port = reader.u16()?;
    let username = reader.opt_text()?;
    let tag_count = reader.u32()?;
    let mut tags = Vec::new();
    for _ in 0..tag_count {
        tags.push(reader.text()?);
    }
    let auth = match reader.u8()? {
        AUTH_PROMPT => HostAuth::Prompt,
        AUTH_PASSWORD => HostAuth::Password(secret_text(reader.bytes()?)?),
        AUTH_AGENT => HostAuth::Agent,
        AUTH_KEY => HostAuth::Key(ItemId(reader.array::<ID_LEN>()?)),
        _ => return Err(VaultError::Format),
    };
    Ok(Host {
        id,
        name,
        group,
        hostname,
        port,
        username,
        tags,
        auth,
    })
}

fn encode_known_host(writer: &mut Writer, known: &KnownHost) -> Result<(), VaultError> {
    writer.raw(&known.id.0);
    writer.text(&known.hostname)?;
    writer.u16(known.port);
    writer.text(&known.algorithm)?;
    writer.bytes(&known.public_key)?;
    writer.text(&known.fingerprint)?;
    writer.raw(&known.first_seen.to_be_bytes());
    writer.raw(&known.last_verified.to_be_bytes());
    Ok(())
}

fn decode_known_host(reader: &mut Reader<'_>) -> Result<KnownHost, VaultError> {
    let id = ItemId(reader.array::<ID_LEN>()?);
    let hostname = reader.text()?;
    let port = reader.u16()?;
    let algorithm = reader.text()?;
    let public_key = reader.bytes()?.to_vec();
    let fingerprint = reader.text()?;
    let first_seen = i64::from_be_bytes(reader.array::<8>()?);
    let last_verified = i64::from_be_bytes(reader.array::<8>()?);
    Ok(KnownHost {
        id,
        hostname,
        port,
        algorithm,
        public_key,
        fingerprint,
        first_seen,
        last_verified,
    })
}

/// Builds a `SecretString` from decrypted bytes. The intermediate `String` is zeroized by
/// `SecretString::new`.
fn secret_text(bytes: &[u8]) -> Result<SecretString, VaultError> {
    let text = std::str::from_utf8(bytes).map_err(|_| VaultError::Format)?;
    Ok(SecretString::new(text.to_owned()))
}

/// Appends fixed-width and length-prefixed fields.
pub(crate) struct Writer {
    buf: Vec<u8>,
}

impl Writer {
    pub(crate) fn new() -> Self {
        Self { buf: Vec::new() }
    }

    pub(crate) fn finish(self) -> Vec<u8> {
        self.buf
    }

    pub(crate) fn raw(&mut self, bytes: &[u8]) {
        self.buf.extend_from_slice(bytes);
    }

    pub(crate) fn u8(&mut self, value: u8) {
        self.buf.push(value);
    }

    pub(crate) fn u16(&mut self, value: u16) {
        self.raw(&value.to_be_bytes());
    }

    pub(crate) fn u32(&mut self, value: u32) {
        self.raw(&value.to_be_bytes());
    }

    pub(crate) fn u64(&mut self, value: u64) {
        self.raw(&value.to_be_bytes());
    }

    /// Writes a count as u32.
    pub(crate) fn count(&mut self, len: usize) -> Result<(), VaultError> {
        self.u32(u32::try_from(len).map_err(|_| VaultError::Format)?);
        Ok(())
    }

    /// Writes a u32 length followed by the bytes.
    pub(crate) fn bytes(&mut self, bytes: &[u8]) -> Result<(), VaultError> {
        self.count(bytes.len())?;
        self.raw(bytes);
        Ok(())
    }

    fn text(&mut self, text: &str) -> Result<(), VaultError> {
        self.bytes(text.as_bytes())
    }

    fn opt_text(&mut self, text: Option<&str>) -> Result<(), VaultError> {
        match text {
            Some(text) => {
                self.u8(1);
                self.text(text)
            }
            None => {
                self.u8(0);
                Ok(())
            }
        }
    }

    fn opt_id(&mut self, id: Option<ItemId>) {
        match id {
            Some(id) => {
                self.u8(1);
                self.raw(&id.0);
            }
            None => self.u8(0),
        }
    }
}

/// Reads fields in the order the writer wrote them. Every read checks the remaining length first.
pub(crate) struct Reader<'a> {
    data: &'a [u8],
}

impl<'a> Reader<'a> {
    pub(crate) fn new(data: &'a [u8]) -> Self {
        Self { data }
    }

    pub(crate) fn take(&mut self, len: usize) -> Result<&'a [u8], VaultError> {
        if len > self.data.len() {
            return Err(VaultError::Format);
        }
        let (head, tail) = self.data.split_at(len);
        self.data = tail;
        Ok(head)
    }

    pub(crate) fn array<const N: usize>(&mut self) -> Result<[u8; N], VaultError> {
        let slice = self.take(N)?;
        let mut out = [0u8; N];
        out.copy_from_slice(slice);
        Ok(out)
    }

    pub(crate) fn u8(&mut self) -> Result<u8, VaultError> {
        Ok(self.array::<1>()?[0])
    }

    pub(crate) fn u16(&mut self) -> Result<u16, VaultError> {
        Ok(u16::from_be_bytes(self.array::<2>()?))
    }

    pub(crate) fn u32(&mut self) -> Result<u32, VaultError> {
        Ok(u32::from_be_bytes(self.array::<4>()?))
    }

    pub(crate) fn u64(&mut self) -> Result<u64, VaultError> {
        Ok(u64::from_be_bytes(self.array::<8>()?))
    }

    /// Reads a u32 length and the bytes it names.
    pub(crate) fn bytes(&mut self) -> Result<&'a [u8], VaultError> {
        let len = usize::try_from(self.u32()?).map_err(|_| VaultError::Format)?;
        self.take(len)
    }

    fn text(&mut self) -> Result<String, VaultError> {
        let raw = self.bytes()?;
        let text = std::str::from_utf8(raw).map_err(|_| VaultError::Format)?;
        Ok(text.to_owned())
    }

    fn opt_text(&mut self) -> Result<Option<String>, VaultError> {
        match self.u8()? {
            0 => Ok(None),
            1 => Ok(Some(self.text()?)),
            _ => Err(VaultError::Format),
        }
    }

    fn opt_id(&mut self) -> Result<Option<ItemId>, VaultError> {
        match self.u8()? {
            0 => Ok(None),
            1 => Ok(Some(ItemId(self.array::<ID_LEN>()?))),
            _ => Err(VaultError::Format),
        }
    }

    /// Fails unless every byte was read.
    pub(crate) fn finish(self) -> Result<(), VaultError> {
        if self.data.is_empty() {
            Ok(())
        } else {
            Err(VaultError::Format)
        }
    }
}

#[cfg(test)]
mod tests {
    use betterm_secret::SecretString;

    use super::*;
    use crate::{ForwardKind, Setting};

    fn host(auth: HostAuth) -> Host {
        Host {
            id: ItemId([3; ID_LEN]),
            name: "build box".to_owned(),
            group: Some(ItemId([4; ID_LEN])),
            hostname: "build.example.test".to_owned(),
            port: 2222,
            username: Some("deploy".to_owned()),
            tags: vec!["ci".to_owned(), "arm".to_owned()],
            auth,
        }
    }

    fn payload(item: Item, tombstone: bool) -> Payload {
        let item_id = item.id();
        let item_type = item.item_type();
        Payload {
            record_id: RecordId([7; ID_LEN]),
            item_id,
            item_type,
            parents: vec![RecordId([1; ID_LEN]), RecordId([2; ID_LEN])],
            revision: 5,
            body: if tombstone {
                Body::Tombstone
            } else {
                Body::Item(item)
            },
        }
    }

    fn known() -> KnownHost {
        KnownHost {
            id: ItemId([5; ID_LEN]),
            hostname: "git.example.test".to_owned(),
            port: 22,
            algorithm: "ssh-ed25519".to_owned(),
            public_key: vec![0, 0, 0, 11, 1, 2, 3],
            fingerprint: "SHA256:abc".to_owned(),
            first_seen: 1_700_000_000,
            last_verified: -1,
        }
    }

    fn assert_host_eq(a: &Host, b: &Host) {
        assert_eq!(a.id, b.id);
        assert_eq!(a.name, b.name);
        assert_eq!(a.group, b.group);
        assert_eq!(a.hostname, b.hostname);
        assert_eq!(a.port, b.port);
        assert_eq!(a.username, b.username);
        assert_eq!(a.tags, b.tags);
        match (&a.auth, &b.auth) {
            (HostAuth::Prompt, HostAuth::Prompt) | (HostAuth::Agent, HostAuth::Agent) => {}
            (HostAuth::Password(x), HostAuth::Password(y)) => {
                assert_eq!(x.expose_secret(), y.expose_secret());
            }
            (HostAuth::Key(x), HostAuth::Key(y)) => assert_eq!(x, y),
            _ => panic!("auth kinds differ"),
        }
    }

    #[test]
    fn host_round_trips_with_each_auth_kind() {
        let variants = [
            HostAuth::Prompt,
            HostAuth::Agent,
            HostAuth::Password(SecretString::new("pässwörd ✓".to_owned())),
            HostAuth::Key(ItemId([9; ID_LEN])),
        ];
        for auth in variants {
            let original = payload(Item::Host(host(auth)), false);
            let bytes = encode_payload(&original).expect("encode");
            let decoded = decode_payload(&bytes).expect("decode");
            assert_eq!(decoded.record_id, original.record_id);
            assert_eq!(decoded.item_id, original.item_id);
            assert_eq!(decoded.item_type, original.item_type);
            assert_eq!(decoded.parents, original.parents);
            assert_eq!(decoded.revision, original.revision);
            let (Body::Item(Item::Host(a)), Body::Item(Item::Host(b))) =
                (&original.body, &decoded.body)
            else {
                panic!("expected host bodies");
            };
            assert_host_eq(a, b);
        }
    }

    #[test]
    fn known_host_round_trips_and_keeps_negative_times() {
        let original = payload(Item::KnownHost(known()), false);
        let bytes = encode_payload(&original).expect("encode");
        let decoded = decode_payload(&bytes).expect("decode");
        let Body::Item(Item::KnownHost(k)) = decoded.body else {
            panic!("expected a known host body");
        };
        assert_eq!(k, known());
    }

    #[test]
    fn tombstone_round_trips_with_no_body_fields() {
        let original = payload(Item::KnownHost(known()), true);
        let bytes = encode_payload(&original).expect("encode");
        let decoded = decode_payload(&bytes).expect("decode");
        assert!(matches!(decoded.body, Body::Tombstone));
        assert_eq!(decoded.item_type, ItemType::KnownHost);
    }

    #[test]
    fn item_types_outside_this_pass_are_not_implemented_for_encoding() {
        let setting = Item::Setting(Setting {
            id: ItemId([6; ID_LEN]),
            key: "theme".to_owned(),
            value: "dark".to_owned(),
        });
        assert_eq!(
            encode_payload(&payload(setting, false)).err(),
            Some(VaultError::NotImplemented)
        );
        let forward = Item::PortForward(crate::PortForward {
            id: ItemId([8; ID_LEN]),
            label: "db".to_owned(),
            host: ItemId([3; ID_LEN]),
            kind: ForwardKind::Local,
            bind_address: "127.0.0.1".to_owned(),
            bind_port: 5432,
            target_host: "db".to_owned(),
            target_port: 5432,
        });
        assert_eq!(
            encode_payload(&payload(forward, false)).err(),
            Some(VaultError::NotImplemented)
        );
    }

    #[test]
    fn a_body_that_belongs_to_another_item_is_integrity() {
        let mut wrong = payload(Item::Host(host(HostAuth::Prompt)), false);
        wrong.item_id = ItemId([0xEE; ID_LEN]);
        assert_eq!(encode_payload(&wrong).err(), Some(VaultError::Integrity));
    }

    #[test]
    fn decoding_rejects_truncation_trailing_bytes_and_unknown_tags() {
        let bytes = encode_payload(&payload(Item::Host(host(HostAuth::Agent)), false))
            .expect("encode")
            .to_vec();
        for cut in 0..bytes.len() {
            assert_eq!(
                decode_payload(&bytes[..cut]).err(),
                Some(VaultError::Format),
                "cut at {cut}"
            );
        }
        let mut trailing = bytes.clone();
        trailing.push(0);
        assert_eq!(decode_payload(&trailing).err(), Some(VaultError::Format));

        let mut unknown_type = bytes.clone();
        unknown_type[16] = 0xFF;
        assert_eq!(
            decode_payload(&unknown_type).err(),
            Some(VaultError::Format)
        );
    }

    #[test]
    fn host_debug_prints_no_name_host_name_or_password() {
        let secret_host = host(HostAuth::Password(SecretString::new(
            "hunter2-do-not-print".to_owned(),
        )));
        let text = format!("{secret_host:?}");
        assert!(!text.contains("build box"));
        assert!(!text.contains("build.example.test"));
        assert!(!text.contains("hunter2"));
        assert!(text.contains("Password"));
    }

    fn group() -> Group {
        Group {
            id: ItemId([0x10; ID_LEN]),
            name: "lab ✓ group".to_owned(),
        }
    }

    fn ssh_key(passphrase: Option<&str>) -> SshKey {
        SshKey {
            id: ItemId([0x20; ID_LEN]),
            name: "build box key".to_owned(),
            pem: SecretBytes::new(b"-----BEGIN OPENSSH PRIVATE KEY-----\nAAAA\n".to_vec()),
            passphrase: passphrase.map(|text| SecretString::new(text.to_owned())),
        }
    }

    #[test]
    fn group_round_trips_with_its_name() {
        let original = payload(Item::Group(group()), false);
        let bytes = encode_payload(&original).expect("encode");
        let decoded = decode_payload(&bytes).expect("decode");
        assert_eq!(decoded.item_type, ItemType::Group);
        let Body::Item(Item::Group(back)) = decoded.body else {
            panic!("expected a group body");
        };
        assert_eq!(back, group());
    }

    #[test]
    fn ssh_key_round_trips_with_and_without_a_passphrase() {
        for passphrase in [None, Some("phrase ✓ test")] {
            let original = payload(Item::SshKey(ssh_key(passphrase)), false);
            let bytes = encode_payload(&original).expect("encode");
            let decoded = decode_payload(&bytes).expect("decode");
            assert_eq!(decoded.item_type, ItemType::SshKey);
            let Body::Item(Item::SshKey(back)) = decoded.body else {
                panic!("expected an ssh key body");
            };
            let want = ssh_key(passphrase);
            assert_eq!(back.id, want.id);
            assert_eq!(back.name, want.name);
            assert_eq!(back.pem.expose_secret(), want.pem.expose_secret());
            assert_eq!(
                back.passphrase.as_ref().map(SecretString::expose_secret),
                want.passphrase.as_ref().map(SecretString::expose_secret)
            );
        }
    }

    #[test]
    fn group_and_ssh_key_payloads_reject_every_truncation() {
        for item in [Item::Group(group()), Item::SshKey(ssh_key(Some("p")))] {
            let bytes = encode_payload(&payload(item, false))
                .expect("encode")
                .to_vec();
            for cut in 0..bytes.len() {
                assert_eq!(
                    decode_payload(&bytes[..cut]).err(),
                    Some(VaultError::Format),
                    "cut at {cut}"
                );
            }
        }
    }

    #[test]
    fn an_unknown_passphrase_presence_tag_is_a_format_error() {
        // With no passphrase the presence tag is the last byte of the payload.
        let bytes = encode_payload(&payload(Item::SshKey(ssh_key(None)), false))
            .expect("encode")
            .to_vec();
        assert_eq!(bytes.last(), Some(&OPTIONAL_ABSENT));
        let mut bad = bytes.clone();
        *bad.last_mut().expect("a last byte") = 2;
        assert_eq!(decode_payload(&bad).err(), Some(VaultError::Format));
    }

    #[test]
    fn an_unknown_auth_tag_is_a_format_error() {
        let bytes = encode_payload(&payload(Item::Host(host(HostAuth::Agent)), false))
            .expect("encode")
            .to_vec();
        // An Agent login has no field after its auth tag, so the tag is the last byte of the payload.
        let auth_tag_index = bytes.len() - 1;
        assert_eq!(bytes[auth_tag_index], AUTH_AGENT);
        let mut bad = bytes.clone();
        bad[auth_tag_index] = 9;
        assert_eq!(decode_payload(&bad).err(), Some(VaultError::Format));
    }

    #[test]
    fn a_key_login_stores_only_the_key_id_and_no_key_bytes() {
        let key_id = ItemId([0x33; ID_LEN]);
        let bytes = encode_payload(&payload(Item::Host(host(HostAuth::Key(key_id))), false))
            .expect("encode")
            .to_vec();
        let tail = &bytes[bytes.len() - ID_LEN..];
        assert_eq!(tail, &key_id.0[..]);
        assert_eq!(bytes[bytes.len() - ID_LEN - 1], AUTH_KEY);
    }
}
