use core::fmt;
use std::io;
use std::pin::Pin;
use std::task::{Context, Poll};

use russh::client::{Handle, Msg};
use russh::{ChannelStream, Disconnect};
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};

use crate::connection::ClientHandler;

/// A byte stream on a subsystem channel, such as `sftp`.
///
/// The stream keeps its connection open. Dropping it closes the channel and then disconnects the connection in
/// the background, when a Tokio runtime runs on the current thread. The stream carries bytes only, so the
/// protocol of the subsystem runs on top of it. `Debug` shows no details of the peer.
pub struct SubsystemStream {
    channel: ChannelStream<Msg>,
    connection: Option<Handle<ClientHandler>>,
}

impl SubsystemStream {
    pub(crate) fn new(connection: Handle<ClientHandler>, channel: ChannelStream<Msg>) -> Self {
        Self {
            channel,
            connection: Some(connection),
        }
    }
}

impl fmt::Debug for SubsystemStream {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SubsystemStream").finish_non_exhaustive()
    }
}

impl AsyncRead for SubsystemStream {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        Pin::new(&mut self.channel).poll_read(cx, buf)
    }
}

impl AsyncWrite for SubsystemStream {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        Pin::new(&mut self.channel).poll_write(cx, buf)
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.channel).poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.channel).poll_shutdown(cx)
    }
}

impl Drop for SubsystemStream {
    fn drop(&mut self) {
        let Some(connection) = self.connection.take() else {
            return;
        };
        // Without a runtime the connection is dropped here, and its tasks end with it.
        if let Ok(runtime) = tokio::runtime::Handle::try_current() {
            runtime.spawn(async move {
                let _ = connection
                    .disconnect(Disconnect::ByApplication, "", "en")
                    .await;
            });
        }
    }
}
