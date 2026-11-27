use core::fmt;

use betterm_secret::SecretBytes;
use russh::client::{Handle, Msg};
use russh::{ChannelMsg, ChannelReadHalf, ChannelWriteHalf, Disconnect};
use tokio::sync::{mpsc, oneshot};

use crate::SshError;
use crate::connection::ClientHandler;

/// Events buffered between the reader task and the caller. When the buffer is full, the reader waits, and SSH
/// flow control then slows the remote side.
const EVENT_BUFFER: usize = 64;
/// Commands buffered between the caller and the writer task.
const COMMAND_BUFFER: usize = 32;

/// Something that happened in a shell. Events arrive in order, and the last one is always `Closed`.
pub enum SessionEvent {
    /// Bytes from the terminal. A PTY merges stdout and stderr, so both arrive here.
    Output(Vec<u8>),
    /// The shell ended. No event follows.
    Closed(CloseReason),
}

impl fmt::Debug for SessionEvent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            // Terminal output can contain typed secrets, so `Debug` shows its length only.
            Self::Output(bytes) => f.debug_struct("Output").field("len", &bytes.len()).finish(),
            Self::Closed(reason) => f.debug_tuple("Closed").field(reason).finish(),
        }
    }
}

/// Why a shell ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CloseReason {
    /// The remote shell ended. `status` is its exit status, when the server sent one.
    Exited {
        /// The exit status of the remote shell.
        status: Option<u32>,
    },
    /// The caller closed the shell with [`ShellSession::close`], or dropped its last handle.
    Requested,
    /// The connection ended without a close message from the server.
    Failed(SshError),
}

/// A request from a [`ShellSession`] to the writer task.
enum Command {
    /// Terminal input. It may hold typed secrets, so it stays secret until it is sent.
    Write(SecretBytes),
    Resize {
        cols: u32,
        rows: u32,
    },
    Close,
}

/// The write side of an open shell. Clones share the same shell.
///
/// Dropping the last clone closes the shell. Output stays readable on the receiver until it reports
/// [`SessionEvent::Closed`].
#[derive(Clone)]
pub struct ShellSession {
    commands: mpsc::Sender<Command>,
}

impl fmt::Debug for ShellSession {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ShellSession").finish_non_exhaustive()
    }
}

impl ShellSession {
    /// Sends `data` to the remote terminal. Writes stay in order with resizes.
    ///
    /// # Errors
    ///
    /// Returns [`SshError::Closed`] when the shell has ended.
    pub async fn write(&self, data: &[u8]) -> Result<(), SshError> {
        self.commands
            .send(Command::Write(SecretBytes::new(data.to_vec())))
            .await
            .map_err(|_| SshError::Closed)
    }

    /// Resizes the PTY to `cols` by `rows` characters. The request is queued in order with the writes. The
    /// server applies it without a reply, so success means the request was queued.
    ///
    /// # Errors
    ///
    /// Returns [`SshError::InvalidInput`] for a zero size, and [`SshError::Closed`] when the shell has ended.
    pub async fn resize(&self, cols: u32, rows: u32) -> Result<(), SshError> {
        if cols == 0 || rows == 0 {
            return Err(SshError::InvalidInput);
        }
        self.commands
            .send(Command::Resize { cols, rows })
            .await
            .map_err(|_| SshError::Closed)
    }

    /// Closes the shell. Closing a shell that has already ended succeeds.
    ///
    /// # Errors
    ///
    /// This function does not fail. It returns `Result` so that callers can use it with `?`.
    pub async fn close(&self) -> Result<(), SshError> {
        // A send error means the writer task has already stopped, which is the state close asks for.
        let _ = self.commands.send(Command::Close).await;
        Ok(())
    }
}

/// Starts the writer and the reader of a shell. `early` is output that arrived before the shell started.
pub(crate) fn spawn(
    handle: Handle<ClientHandler>,
    read: ChannelReadHalf,
    write: ChannelWriteHalf<Msg>,
    early: Vec<SessionEvent>,
) -> (ShellSession, mpsc::Receiver<SessionEvent>) {
    let (command_tx, command_rx) = mpsc::channel(COMMAND_BUFFER);
    let (event_tx, event_rx) = mpsc::channel(EVENT_BUFFER);
    let (close_tx, close_rx) = oneshot::channel();
    let (reader_stopped_tx, reader_stopped_rx) = oneshot::channel();
    tokio::spawn(run_writer(write, command_rx, close_tx, reader_stopped_rx));
    tokio::spawn(run_reader(
        handle,
        read,
        event_tx,
        early,
        close_rx,
        reader_stopped_tx,
    ));
    (
        ShellSession {
            commands: command_tx,
        },
        event_rx,
    )
}

/// Sends commands to the channel. It owns the write half, so a write that waits for the remote window never
/// holds up the reader.
async fn run_writer(
    write: ChannelWriteHalf<Msg>,
    mut commands: mpsc::Receiver<Command>,
    close_requested: oneshot::Sender<()>,
    mut reader_stopped: oneshot::Receiver<()>,
) {
    loop {
        let command = tokio::select! {
            _ = &mut reader_stopped => return,
            command = commands.recv() => command,
        };
        match command {
            Some(Command::Write(data)) => {
                if write.data(data.expose_secret()).await.is_err() {
                    return;
                }
            }
            Some(Command::Resize { cols, rows }) => {
                if write.window_change(cols, rows, 0, 0).await.is_err() {
                    return;
                }
            }
            // `None` means every ShellSession clone was dropped, which also closes the shell.
            Some(Command::Close) | None => {
                let _ = write.eof().await;
                let _ = write.close().await;
                let _ = close_requested.send(());
                return;
            }
        }
    }
}

/// Forwards the output to the caller until the shell ends. It owns the connection, so the connection stays open
/// for as long as the shell runs, and it disconnects when the shell ends.
async fn run_reader(
    handle: Handle<ClientHandler>,
    mut read: ChannelReadHalf,
    events: mpsc::Sender<SessionEvent>,
    early: Vec<SessionEvent>,
    mut close_requested: oneshot::Receiver<()>,
    reader_stopped: oneshot::Sender<()>,
) {
    let reason = pump(&mut read, &events, early, &mut close_requested, &handle).await;
    let _ = handle.disconnect(Disconnect::ByApplication, "", "en").await;
    // Dropping `reader_stopped` on return tells the writer to stop.
    drop(reader_stopped);
    let _ = events.send(SessionEvent::Closed(reason)).await;
}

/// Runs the read loop and returns the reason the shell ended.
async fn pump(
    read: &mut ChannelReadHalf,
    events: &mpsc::Sender<SessionEvent>,
    early: Vec<SessionEvent>,
    close_requested: &mut oneshot::Receiver<()>,
    handle: &Handle<ClientHandler>,
) -> CloseReason {
    for event in early {
        if events.send(event).await.is_err() {
            return CloseReason::Requested;
        }
    }
    let mut status = None;
    let mut close_pending = true;
    loop {
        tokio::select! {
            // The caller dropped the event receiver, so nobody reads the shell any more.
            _ = events.closed() => return CloseReason::Requested,
            sent = &mut *close_requested, if close_pending => {
                // An error means the writer stopped without a close request, so the wait is over.
                if sent.is_ok() {
                    return CloseReason::Requested;
                }
                close_pending = false;
            }
            message = read.wait() => match message {
                Some(ChannelMsg::Data { data }) => {
                    if events.send(SessionEvent::Output(data.to_vec())).await.is_err() {
                        return CloseReason::Requested;
                    }
                }
                Some(ChannelMsg::ExtendedData { data, .. }) => {
                    if events.send(SessionEvent::Output(data.to_vec())).await.is_err() {
                        return CloseReason::Requested;
                    }
                }
                Some(ChannelMsg::ExitStatus { exit_status }) => status = Some(exit_status),
                Some(ChannelMsg::Close) => return CloseReason::Exited { status },
                // russh drops the channel when the server closes it, and the receiver then yields `None` with no
                // Close message. A shell that reported its exit status ended normally. Without a status, the
                // shell ended as well, unless the session task has stopped too, which means the transport failed.
                None => {
                    return match (status, handle.is_closed()) {
                        (Some(_), _) => CloseReason::Exited { status },
                        (None, true) => CloseReason::Failed(SshError::Closed),
                        (None, false) => CloseReason::Exited { status: None },
                    };
                }
                Some(_) => {}
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_of_output_shows_the_length_only() {
        let event = SessionEvent::Output(b"typed-secret-text".to_vec());
        let rendered = format!("{event:?}");
        assert_eq!(rendered, "Output { len: 17 }");
        assert!(!rendered.contains("typed"));
    }

    #[test]
    fn debug_of_closed_shows_the_reason() {
        let event = SessionEvent::Closed(CloseReason::Exited { status: Some(3) });
        assert_eq!(format!("{event:?}"), "Closed(Exited { status: Some(3) })");
    }
}
