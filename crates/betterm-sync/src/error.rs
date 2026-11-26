use core::time::Duration;

use thiserror::Error;

/// Errors returned by betterm-sync backends (ADR 0007, Sync errors).
///
/// Messages never include record ids, item ids, host names, or key material.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum SyncError {
    /// The request was not made by a valid, unexpired session.
    #[error("not signed in or the session has expired")]
    Unauthenticated,
    /// The account is over its storage quota.
    #[error("storage quota exceeded")]
    QuotaExceeded,
    /// The backend asked the client to wait before retrying.
    #[error("rate limited, retry after the given delay")]
    RateLimited {
        /// The minimum delay before the next attempt.
        retry_after: Duration,
    },
    /// The record, header, or manifest is larger than the backend accepts.
    #[error("record is too large")]
    TooLarge,
    /// A conditional write lost to a newer version. Re-read and merge before retrying.
    #[error("the stored version changed; re-read before writing")]
    PreconditionFailed,
    /// A record with the same id has different bytes, or a payload does not verify.
    /// Nothing was overwritten.
    #[error("integrity check failed")]
    Integrity,
    /// The manifest or header is older than the state this device has already seen.
    /// The user must accept the older state explicitly.
    #[error("older state than this device has already seen")]
    RollbackDetected,
    /// The backend could not be reached, or it returned an unusable response.
    #[error("backend unavailable")]
    Unavailable,
}
