//! Parsing a vault file: the header, the body and each record (ADR 0006 and ADR 0007 layouts).

use super::*;

/// Parses a whole file. Checks the layout only: no key is needed, so no Argon2id runs here.
///
/// # Errors
///
/// Returns [`VaultError::Format`] for a wrong magic, an unsupported version or epoch, a body or record
/// that does not have the layout above, a KDF cost outside the ADR 0009 bounds, or trailing bytes.
pub(crate) fn parse(bytes: &[u8]) -> Result<VaultFile, VaultError> {
    let mut reader = Reader::new(bytes);
    let header = read_header(&mut reader)?;
    let record_count = reader.u32()?;
    let mut records = Vec::new();
    for _ in 0..record_count {
        records.push(parse_record(&mut reader)?);
    }
    reader.finish()?;
    Ok(VaultFile { header, records })
}

/// Parses the header of a folder header file, which is the header of a vault file with no records (ADR 0011, D4).
///
/// # Errors
///
/// Returns [`VaultError::Format`] for the same header errors as [`parse`], or for trailing bytes.
pub(crate) fn parse_header(bytes: &[u8]) -> Result<HeaderState, VaultError> {
    let mut reader = Reader::new(bytes);
    let header = read_header(&mut reader)?;
    reader.finish()?;
    Ok(header)
}

/// Reads the header of a file: the magic, the fields the MAC covers, the body and the MAC (ADR 0011, D10).
fn read_header(reader: &mut Reader) -> Result<HeaderState, VaultError> {
    if reader.take(MAGIC.len())? != &MAGIC[..] {
        return Err(VaultError::Format);
    }
    let vault_id = VaultId(reader.array::<16>()?);
    if reader.u32()? != FORMAT_VERSION {
        return Err(VaultError::Format);
    }
    let header_id = HeaderId(reader.array::<16>()?);
    let writer = WriterId::from_bytes(reader.array::<16>()?);
    let header_revision = reader.u64()?;
    if reader.u32()? != KEY_EPOCH {
        return Err(VaultError::Format);
    }
    let attempt_id = reader.array::<ATTEMPT_ID_LEN>()?;
    let parent_count = usize::try_from(reader.u32()?).map_err(|_| VaultError::Format)?;
    if parent_count > MAX_PARENTS {
        return Err(VaultError::Format);
    }
    let mut parents = Vec::with_capacity(parent_count);
    for _ in 0..parent_count {
        parents.push(HeaderId(reader.array::<16>()?));
    }
    let body = reader.bytes()?;
    let mac = reader.array::<MAC_LEN>()?;

    let parts = parse_body(body)?;
    Ok(HeaderState {
        vault_id,
        header_id,
        writer,
        attempt_id,
        parents,
        header_revision,
        kdf: parts.kdf,
        salt: parts.salt,
        password_wrap: parts.password_wrap,
        recovery_wrap: parts.recovery_wrap,
        mac,
    })
}

pub(super) struct BodyParts {
    kdf: KdfParams,
    salt: [u8; SALT_LEN],
    password_wrap: Vec<u8>,
    recovery_wrap: Vec<u8>,
}

pub(super) fn parse_body(body: &[u8]) -> Result<BodyParts, VaultError> {
    let mut reader = Reader::new(body);
    if reader.u8()? != KDF_ARGON2ID {
        return Err(VaultError::Format);
    }
    let memory_kib = reader.u32()?;
    let iterations = reader.u32()?;
    let parallelism = reader.u32()?;
    let kdf = KdfParams {
        memory_kib,
        iterations,
        parallelism,
    };
    validate_kdf_params(&kdf).map_err(|_| VaultError::Format)?;

    let salt_bytes = reader.bytes()?;
    let salt: [u8; SALT_LEN] = salt_bytes.try_into().map_err(|_| VaultError::Format)?;
    let password_wrap = exact_wrap(reader.bytes()?)?;
    let recovery_wrap = exact_wrap(reader.bytes()?)?;
    reader.finish()?;
    Ok(BodyParts {
        kdf,
        salt,
        password_wrap,
        recovery_wrap,
    })
}

pub(super) fn exact_wrap(bytes: &[u8]) -> Result<Vec<u8>, VaultError> {
    if bytes.len() == WRAP_LEN {
        Ok(bytes.to_vec())
    } else {
        Err(VaultError::Format)
    }
}

pub(super) fn parse_record(reader: &mut Reader<'_>) -> Result<RecordEnvelope, VaultError> {
    let record_id = RecordId(reader.array::<16>()?);
    let revision = reader.u64()?;
    let parent_count = reader.u32()?;
    let mut parents = Vec::new();
    for _ in 0..parent_count {
        parents.push(RecordId(reader.array::<16>()?));
    }
    let key_epoch = reader.u32()?;
    let envelope_version = reader.u16()?;
    let nonce = reader.array::<NONCE_LEN>()?;
    let ciphertext = reader.bytes()?;
    if ciphertext.len() < TAG_LEN {
        return Err(VaultError::Format);
    }
    Ok(RecordEnvelope {
        record_id,
        revision,
        parents,
        key_epoch,
        envelope_version,
        nonce,
        ciphertext: ciphertext.to_vec(),
    })
}
