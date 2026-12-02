//! The missing-reference state of folder syncs (ADR 0007, item 21). A head that a manifest lists and this device does not hold
//! is waiting. The time it was first found missing is kept in `<vault file>.missing`, beside the vault file, so that a
//! restart does not restart the 24-hour count. The state is local: it is not part of the vault file.

use std::fmt::Write as _;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use betterm_sync::RecordId;

use super::device::{from_hex16, to_hex};
use super::*;

/// How long a head may be missing before it is reported as an integrity error (ADR 0007, item 21): 24 hours.
pub(crate) const MISSING_LIMIT_SECS: u64 = 24 * 60 * 60;

/// The current time in seconds since the epoch. Zero when the clock is before the epoch.
pub(crate) fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs())
}

impl VaultSlot {
    /// Records which heads are missing at `now`, and returns the heads that have been missing for the whole limit. A head
    /// that is no longer missing is forgotten. The state is written only when it changed.
    ///
    /// # Errors
    ///
    /// Returns `vault-io` when the state file cannot be read or written.
    pub(crate) fn update_missing(
        &self,
        missing: &[RecordId],
        now: u64,
    ) -> Result<Vec<RecordId>, CoreError> {
        let path = missing_path(self.path.as_deref())?;
        let known = read_entries(&path)?;
        let (kept, expired) = advance(&known, missing, now);
        if kept != known {
            write_entries(&path, &kept)?;
        }
        Ok(expired)
    }
}

/// The new state: each head that is still missing keeps its first-missing time, and a new one starts at `now`. Also returns
/// the heads that have been missing for the limit.
fn advance(
    known: &[(RecordId, u64)],
    missing: &[RecordId],
    now: u64,
) -> (Vec<(RecordId, u64)>, Vec<RecordId>) {
    let mut kept: Vec<(RecordId, u64)> = Vec::with_capacity(missing.len());
    let mut expired = Vec::new();
    for id in missing {
        let since = known
            .iter()
            .find(|(known_id, _)| known_id == id)
            .map_or(now, |(_, since)| *since);
        if now.saturating_sub(since) >= MISSING_LIMIT_SECS {
            expired.push(*id);
        }
        kept.push((*id, since));
    }
    kept.sort_by_key(|entry| entry.0.0);
    (kept, expired)
}

fn missing_path(vault: Option<&Path>) -> Result<PathBuf, CoreError> {
    let vault = vault.ok_or_else(|| CoreError::of(ErrorCode::VaultIo))?;
    let mut name = vault.as_os_str().to_owned();
    name.push(".missing");
    Ok(PathBuf::from(name))
}

/// Reads the state. A missing file is an empty state. A line that does not parse is dropped, so its count restarts, which
/// only delays a report.
fn read_entries(path: &Path) -> Result<Vec<(RecordId, u64)>, CoreError> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(_) => return Err(CoreError::of(ErrorCode::VaultIo)),
    };
    Ok(text
        .lines()
        .filter_map(|line| {
            let mut parts = line.split_whitespace();
            let id = from_hex16(parts.next()?)?;
            let since = parts.next()?.parse::<u64>().ok()?;
            Some((RecordId(id), since))
        })
        .collect())
}

/// Writes the state through a temporary file and a rename, so an interrupted write leaves the old state.
fn write_entries(path: &Path, entries: &[(RecordId, u64)]) -> Result<(), CoreError> {
    let mut text = String::new();
    for (id, since) in entries {
        let _ = writeln!(text, "{} {since}", to_hex(&id.0));
    }
    let mut temp_name = path.as_os_str().to_owned();
    temp_name.push(".tmp");
    let temp = PathBuf::from(temp_name);
    fs::write(&temp, text.as_bytes())
        .and_then(|()| fs::rename(&temp, path))
        .map_err(|_| CoreError::of(ErrorCode::VaultIo))
}
