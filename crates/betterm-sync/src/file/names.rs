//! The file names of the folder backend (ADR 0007, Folder layout). A name is a function of its inputs. A string that is
//! not a canonical name parses to `None`, so a listing skips it without an error. Temporary names start with a dot, so
//! they never parse as a record, header, or manifest.

use core::fmt;

use crate::RecordId;
use crate::header_select::HeaderId;

/// Length in bytes of a record id and of a writer id.
const ID_LEN: usize = 16;

/// Identifies a device as the writer of its headers and manifests. It is 16 random bytes, created once per device and
/// kept in local state. Names carry it as 32 lowercase hex digits. It is not the device name.
#[derive(
    Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
pub struct WriterId([u8; ID_LEN]);

impl WriterId {
    /// Wraps the 16 bytes generated once for this device.
    #[must_use]
    pub const fn from_bytes(bytes: [u8; ID_LEN]) -> Self {
        Self(bytes)
    }

    /// The 16 bytes of this writer id.
    #[must_use]
    pub const fn as_bytes(&self) -> &[u8; ID_LEN] {
        &self.0
    }
}

impl fmt::Debug for WriterId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WriterId").finish_non_exhaustive()
    }
}

/// The file name of a record: its id as 32 lowercase hex digits.
#[must_use]
pub fn record_file_name(id: RecordId) -> String {
    hex(&id.0)
}

/// The record id that a file name holds, or `None` for any name that is not 32 lowercase hex digits.
#[must_use]
pub fn parse_record_file_name(name: &str) -> Option<RecordId> {
    parse_hex(name).map(RecordId)
}

/// The file name of a header: `header-<header id>`, the id as 32 lowercase hex digits (ADR 0011, D10). A name built
/// from the revision would make the revision the identity of a header, so it does not carry one.
#[must_use]
pub fn header_file_name(header_id: HeaderId) -> String {
    format!("header-{}", hex(&header_id.0))
}

/// The header id of a file name, or `None` for any other name.
#[must_use]
pub fn parse_header_file_name(name: &str) -> Option<HeaderId> {
    name.strip_prefix("header-")
        .and_then(parse_hex)
        .map(HeaderId)
}

/// The file name of a manifest: `manifest-<sequence>-<writer>`. The sequence is decimal, the writer is hex.
#[must_use]
pub fn manifest_file_name(sequence: u64, writer: WriterId) -> String {
    numbered("manifest", sequence, writer)
}

/// The manifest sequence and writer of a file name, or `None` for any other name.
#[must_use]
pub fn parse_manifest_file_name(name: &str) -> Option<(u64, WriterId)> {
    parse_numbered("manifest", name)
}

fn numbered(prefix: &str, number: u64, writer: WriterId) -> String {
    format!("{prefix}-{number}-{}", hex(&writer.0))
}

fn parse_numbered(prefix: &str, name: &str) -> Option<(u64, WriterId)> {
    let rest = name.strip_prefix(prefix)?.strip_prefix('-')?;
    let (number, writer) = rest.split_once('-')?;
    Some((parse_canonical_u64(number)?, WriterId(parse_hex(writer)?)))
}

const DIGITS: &[u8; 16] = b"0123456789abcdef";

fn hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for &byte in bytes {
        out.push(char::from(DIGITS[usize::from(byte >> 4)]));
        out.push(char::from(DIGITS[usize::from(byte & 0x0f)]));
    }
    out
}

/// Parses exactly 32 lowercase hex digits into 16 bytes. Any other text is `None`.
fn parse_hex(text: &str) -> Option<[u8; ID_LEN]> {
    let digits = text.as_bytes();
    if digits.len() != 2 * ID_LEN {
        return None;
    }
    let mut out = [0u8; ID_LEN];
    // The length check above makes the remainder empty, so only the 16 pairs are used.
    let (pairs, _) = digits.as_chunks::<2>();
    for (slot, pair) in out.iter_mut().zip(pairs) {
        *slot = (nibble(pair[0])? << 4) | nibble(pair[1])?;
    }
    Some(out)
}

fn nibble(digit: u8) -> Option<u8> {
    match digit {
        b'0'..=b'9' => Some(digit - b'0'),
        b'a'..=b'f' => Some(digit - b'a' + 10),
        _ => None,
    }
}

/// Parses a decimal number that formats back to the same text: digits only, no sign, and no leading zero.
fn parse_canonical_u64(text: &str) -> Option<u64> {
    let canonical = !text.is_empty()
        && text.bytes().all(|byte| byte.is_ascii_digit())
        && (text == "0" || !text.starts_with('0'));
    if !canonical {
        return None;
    }
    text.parse().ok()
}
