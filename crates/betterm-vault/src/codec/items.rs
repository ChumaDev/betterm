//! Encoding and decoding of the item bodies (ADR 0007 record format). Each item type has one encoder and one decoder.
//! The primitives come from `codec::primitives`, and the item-type constants from `codec`.

use betterm_secret::{SecretBytes, SecretString};

use super::primitives::{Reader, Writer};
use super::*;

pub(super) fn encode_item(writer: &mut Writer, item: &Item) -> Result<(), VaultError> {
    match item {
        Item::Group(group) => encode_group(writer, group),
        Item::Host(host) => encode_host(writer, host),
        Item::SshKey(key) => encode_ssh_key(writer, key),
        Item::KnownHost(known) => encode_known_host(writer, known),
        _ => Err(VaultError::NotImplemented),
    }
}

pub(super) fn decode_item(
    reader: &mut Reader<'_>,
    item_type: ItemType,
) -> Result<Item, VaultError> {
    match item_type {
        ItemType::Group => Ok(Item::Group(decode_group(reader)?)),
        ItemType::Host => Ok(Item::Host(decode_host(reader)?)),
        ItemType::SshKey => Ok(Item::SshKey(decode_ssh_key(reader)?)),
        ItemType::KnownHost => Ok(Item::KnownHost(decode_known_host(reader)?)),
        _ => Err(VaultError::Format),
    }
}

pub(super) fn encode_group(writer: &mut Writer, group: &Group) -> Result<(), VaultError> {
    writer.raw(&group.id.0);
    writer.text(&group.name)
}

pub(super) fn decode_group(reader: &mut Reader<'_>) -> Result<Group, VaultError> {
    let id = ItemId(reader.array::<ID_LEN>()?);
    let name = reader.text()?;
    Ok(Group { id, name })
}

/// Writes the id, the name, and the PEM bytes as length-prefixed fields, then the optional passphrase behind its
/// presence tag. The PEM bytes and the passphrase are read through `expose_secret` here alone (CLAUDE.md rule 11).
pub(super) fn encode_ssh_key(writer: &mut Writer, key: &SshKey) -> Result<(), VaultError> {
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

pub(super) fn decode_ssh_key(reader: &mut Reader<'_>) -> Result<SshKey, VaultError> {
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

pub(super) fn encode_host(writer: &mut Writer, host: &Host) -> Result<(), VaultError> {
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

pub(super) fn decode_host(reader: &mut Reader<'_>) -> Result<Host, VaultError> {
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

pub(super) fn encode_known_host(writer: &mut Writer, known: &KnownHost) -> Result<(), VaultError> {
    writer.raw(&known.id.0);
    writer.text(&known.hostname)?;
    writer.u16(known.port);
    writer.text(&known.algorithm)?;
    writer.bytes(&known.public_key)?;
    writer.text(&known.fingerprint)?;
    writer.raw(&known.first_seen.to_be_bytes());
    writer.raw(&known.last_verified.to_be_bytes());
    match known.replaced_at {
        None => writer.u8(OPTIONAL_ABSENT),
        Some(at) => {
            writer.u8(OPTIONAL_PRESENT);
            writer.raw(&at.to_be_bytes());
        }
    }
    Ok(())
}

pub(super) fn decode_known_host(reader: &mut Reader<'_>) -> Result<KnownHost, VaultError> {
    let id = ItemId(reader.array::<ID_LEN>()?);
    let hostname = reader.text()?;
    let port = reader.u16()?;
    let algorithm = reader.text()?;
    let public_key = reader.bytes()?.to_vec();
    let fingerprint = reader.text()?;
    let first_seen = i64::from_be_bytes(reader.array::<8>()?);
    let last_verified = i64::from_be_bytes(reader.array::<8>()?);
    let replaced_at = match reader.u8()? {
        OPTIONAL_ABSENT => None,
        OPTIONAL_PRESENT => Some(i64::from_be_bytes(reader.array::<8>()?)),
        _ => return Err(VaultError::Format),
    };
    Ok(KnownHost {
        id,
        hostname,
        port,
        algorithm,
        public_key,
        fingerprint,
        first_seen,
        last_verified,
        replaced_at,
    })
}

/// Builds a `SecretString` from decrypted bytes. The intermediate `String` is zeroized by
/// `SecretString::new`.
pub(super) fn secret_text(bytes: &[u8]) -> Result<SecretString, VaultError> {
    let text = std::str::from_utf8(bytes).map_err(|_| VaultError::Format)?;
    Ok(SecretString::new(text.to_owned()))
}
