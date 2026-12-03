//! Requests on a channel: the wait for each reply, and the mapping of channel failures.

use russh::client::Msg;
use russh::{Channel, ChannelMsg, Error as RusshError};

use crate::SshError;
use crate::shell::SessionEvent;

#[cfg(test)]
mod tests;

/// Waits for the reply to the last channel request. Output that arrives before the reply is kept, so the reader
/// can send it first.
pub(super) async fn await_reply(
    channel: &mut Channel<Msg>,
    early: &mut Vec<SessionEvent>,
) -> Result<(), SshError> {
    loop {
        match channel.wait().await {
            Some(ChannelMsg::Success) => return Ok(()),
            Some(ChannelMsg::Failure) => return Err(SshError::Protocol),
            Some(ChannelMsg::Data { data }) => early.push(SessionEvent::Output(data.to_vec())),
            Some(ChannelMsg::ExtendedData { data, .. }) => {
                early.push(SessionEvent::Output(data.to_vec()));
            }
            Some(ChannelMsg::Eof | ChannelMsg::Close) | None => return Err(SshError::Closed),
            Some(_) => {}
        }
    }
}

/// Maps a failure from a channel or an authentication request.
pub(super) fn map_channel_error(error: RusshError) -> SshError {
    match error {
        // Inconsistent means that a pending reply was dropped with its session, so the connection has ended too.
        RusshError::SendError
        | RusshError::Disconnect
        | RusshError::HUP
        | RusshError::Inconsistent => SshError::Closed,
        _ => SshError::Protocol,
    }
}
