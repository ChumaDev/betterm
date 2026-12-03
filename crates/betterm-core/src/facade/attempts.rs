//! The connection attempts in progress. An attempt registers after its login has read the host. A discard of a staged
//! Quick connect target cancels the attempts of that target, and a lock cancels every attempt. Every poll of an
//! attempt's work and every cancel run under one gate. So once a cancel has returned, no poll of the work starts, and
//! no password is handed to the SSH layer after that. A cancelled attempt drops its future, and with it the options and
//! the password that the future holds. A password handed to the SSH layer before a cancel is not recalled, and the SSH
//! layer may still write it.

use std::collections::HashMap;
use std::future::{Future, poll_fn};
use std::pin::{Pin, pin};
use std::sync::Mutex;
use std::task::Poll;

use tokio::sync::oneshot;
use uuid::Uuid;

use crate::error::ErrorCode;
use crate::session::locked;

use super::Betterm;

/// The attempts in progress, by attempt id. Each keeps its host, whether it is a staged target, and the channel that
/// cancels it.
#[derive(Default)]
pub(super) struct Attempts {
    table: Mutex<HashMap<Uuid, Pending>>,
    /// Held by each poll of an attempt's work and by each cancel. The order is `gate`, then `table`, and no code takes
    /// `table` before `gate`.
    gate: Mutex<()>,
}

struct Pending {
    host: Uuid,
    staged: bool,
    cancel: oneshot::Sender<ErrorCode>,
}

impl Attempts {
    /// Registers an attempt to `host`. The attempt is removed when it is dropped.
    pub(super) fn begin(&self, host: Uuid, staged: bool) -> Attempt<'_> {
        let (cancel, cancelled) = oneshot::channel();
        let id = Uuid::now_v7();
        locked(&self.table).insert(
            id,
            Pending {
                host,
                staged,
                cancel,
            },
        );
        Attempt {
            attempts: self,
            id,
            cancelled: Some(cancelled),
        }
    }

    /// Cancels the attempts to the staged target `host`, with `code`. An attempt to a saved host is not touched.
    pub(super) fn cancel_staged(&self, host: Uuid, code: ErrorCode) {
        let _gate = locked(&self.gate);
        let mut table = locked(&self.table);
        let ids: Vec<Uuid> = table
            .iter()
            .filter(|(_, pending)| pending.staged && pending.host == host)
            .map(|(id, _)| *id)
            .collect();
        for id in ids {
            if let Some(pending) = table.remove(&id) {
                let _ = pending.cancel.send(code);
            }
        }
    }

    /// Cancels every attempt, with `code`. A lock calls it, after the vault is locked.
    pub(super) fn cancel_all(&self, code: ErrorCode) {
        let _gate = locked(&self.gate);
        let drained: Vec<Pending> = locked(&self.table)
            .drain()
            .map(|(_, pending)| pending)
            .collect();
        for pending in drained {
            let _ = pending.cancel.send(code);
        }
    }

    fn end(&self, id: Uuid) {
        locked(&self.table).remove(&id);
    }
}

/// A registered attempt. Dropping it removes it from the table.
pub(super) struct Attempt<'a> {
    attempts: &'a Attempts,
    id: Uuid,
    cancelled: Option<oneshot::Receiver<ErrorCode>>,
}

impl Attempt<'_> {
    /// Runs `work` until it ends or the attempt is cancelled. A cancel returns its code, and `work` is dropped at once.
    /// Each poll holds the gate. A cancel waits for a poll in progress, and a poll after a cancel sees the cancel first.
    pub(super) async fn run<F: Future>(&mut self, work: F) -> Result<F::Output, ErrorCode> {
        let mut work = pin!(work);
        poll_fn(|cx| {
            let _gate = locked(&self.attempts.gate);
            if let Some(cancelled) = self.cancelled.as_mut() {
                let ready = Pin::new(cancelled).poll(cx);
                match ready {
                    Poll::Ready(Ok(code)) => return Poll::Ready(Err(code)),
                    // The sender was dropped without a cancel, so there is nothing to wait for.
                    Poll::Ready(Err(_)) => self.cancelled = None,
                    Poll::Pending => {}
                }
            }
            work.as_mut().poll(cx).map(Ok)
        })
        .await
    }
}

impl Drop for Attempt<'_> {
    fn drop(&mut self) {
        self.attempts.end(self.id);
    }
}

impl Betterm {
    /// Whether an attempt for `host` may go on: the vault is open, and a staged target is still staged. A discard or a
    /// lock changes this state before it cancels, so a check made after the registration does not miss either one.
    pub(super) fn may_go_on(&self, host: Uuid, staged: bool) -> Result<(), ErrorCode> {
        if !self.vault_is_open() {
            return Err(ErrorCode::VaultLocked);
        }
        if staged && !locked(&self.quick).contains_key(&host) {
            return Err(ErrorCode::NotFound);
        }
        Ok(())
    }
}
