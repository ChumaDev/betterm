use uuid::Uuid;

/// Identifies one open terminal session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SessionId(Uuid);

impl SessionId {
    /// Wraps an existing id.
    #[must_use]
    pub fn from_uuid(id: Uuid) -> Self {
        Self(id)
    }

    /// Returns the underlying id.
    #[must_use]
    pub fn as_uuid(&self) -> Uuid {
        self.0
    }
}

/// An event on a session, delivered to the UI on a broadcast channel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionEvent {
    /// Terminal output from the remote side. Treat it as sensitive and never log it above debug level.
    Output { session: SessionId, data: Vec<u8> },
    /// The session has closed, either by request or because the remote side hung up.
    Closed { session: SessionId },
}
