//! The idle timer of the vault: auto-lock (docs/DESIGN.md section 5.15). It records the last time the user was active and
//! says when the vault has been idle for longer than its limit. It reads no clock of its own. The caller passes the time,
//! so the rule is tested with a fake clock.

use std::time::{Duration, Instant};

/// The auto-lock limit that a new vault starts with: 15 minutes. DESIGN 5.15 lists off, 5, 15 and 60 minutes, and leaves
/// the timing open until the Settings screen ships, so this is the default until then.
pub const DEFAULT_AUTO_LOCK: Duration = Duration::from_secs(15 * 60);

/// The idle state of one vault. `limit` is `None` when auto-lock is off.
#[derive(Debug)]
pub struct IdleTimer {
    limit: Option<Duration>,
    last_activity: Instant,
}

impl IdleTimer {
    /// A timer whose last activity is `now`.
    #[must_use]
    pub fn new(limit: Option<Duration>, now: Instant) -> Self {
        Self {
            limit,
            last_activity: now,
        }
    }

    /// Records activity at `now`. A time earlier than the last activity does not move the timer back.
    pub fn touch(&mut self, now: Instant) {
        if now > self.last_activity {
            self.last_activity = now;
        }
    }

    /// True when auto-lock is on and the vault has been idle for longer than the limit at `now`.
    #[must_use]
    pub fn is_due(&self, now: Instant) -> bool {
        match self.limit {
            Some(limit) => now.saturating_duration_since(self.last_activity) > limit,
            None => false,
        }
    }
}

#[cfg(test)]
mod tests;
