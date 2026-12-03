use std::io;

use betterm_ssh::SshError;
use russh_sftp::client::error::Error as ClientError;
use russh_sftp::protocol::StatusCode;
use thiserror::Error;

/// Errors returned by betterm-sftp.
///
/// No variant carries a path, a file name, a host name, or the text of a server message. The only text that
/// `Failed` carries is a fixed phrase, so it is safe to show.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum SftpError {
    /// The file or folder does not exist.
    #[error("file or folder not found")]
    NotFound,
    /// The target already exists, so the operation did not replace it.
    #[error("file or folder already exists")]
    PathExists,
    /// The server or the local system refused the operation.
    #[error("permission denied")]
    PermissionDenied,
    /// The SFTP session is closed, or the connection ended.
    #[error("SFTP session is closed")]
    Closed,
    /// The path is empty or contains a NUL byte.
    #[error("path is not valid")]
    InvalidPath,
    /// The operation failed for another reason. The text is a fixed phrase.
    #[error("{0}")]
    Failed(&'static str),
    /// Opening the SSH connection or the SFTP subsystem failed. The host key and authentication errors come
    /// through here, so the caller can show the host key prompt.
    #[error(transparent)]
    Ssh(#[from] SshError),
}

pub(crate) const MSG_SERVER_FAILURE: &str = "the server could not complete the operation";
pub(crate) const MSG_BAD_REPLY: &str = "the server sent an unexpected reply";
pub(crate) const MSG_UNSUPPORTED: &str = "the server does not support this operation";
pub(crate) const MSG_TIMEOUT: &str = "the server did not reply in time";
pub(crate) const MSG_LIMIT: &str = "the request exceeds a limit of the server";
pub(crate) const MSG_TRANSFER: &str = "the transfer did not complete";
pub(crate) const MSG_LOCAL: &str = "the local file could not be read or written";
pub(crate) const MSG_NOT_A_FILE: &str = "the path is not a regular file";
pub(crate) const MSG_TOO_LARGE: &str = "the file is larger than the 100 MiB transfer limit";

/// Maps a status code of the server to an error. The server's own message text is dropped.
pub(crate) fn map_status(code: StatusCode) -> SftpError {
    match code {
        StatusCode::NoSuchFile => SftpError::NotFound,
        StatusCode::PermissionDenied => SftpError::PermissionDenied,
        StatusCode::NoConnection | StatusCode::ConnectionLost => SftpError::Closed,
        StatusCode::Failure | StatusCode::BadMessage => SftpError::Failed(MSG_SERVER_FAILURE),
        StatusCode::OpUnsupported => SftpError::Failed(MSG_UNSUPPORTED),
        StatusCode::Ok | StatusCode::Eof => SftpError::Failed(MSG_BAD_REPLY),
    }
}

/// Maps a failure of a request made through russh-sftp.
pub(crate) fn map_client_error(error: ClientError) -> SftpError {
    match error {
        ClientError::Status(status) => map_status(status.status_code),
        // An I/O failure on the channel means the transport is gone.
        ClientError::IO(_) => SftpError::Closed,
        ClientError::Timeout => SftpError::Failed(MSG_TIMEOUT),
        ClientError::Limited(_) => SftpError::Failed(MSG_LIMIT),
        ClientError::UnexpectedBehavior(message) if is_stopped_task(&message) => SftpError::Closed,
        ClientError::UnexpectedPacket | ClientError::UnexpectedBehavior(_) => {
            SftpError::Failed(MSG_BAD_REPLY)
        }
    }
}

/// russh-sftp reports a background task that has stopped as a send or receive error, and turns it into text.
/// This is the only way to tell that the session is gone from the outside.
fn is_stopped_task(message: &str) -> bool {
    message.starts_with("SendError") || message.starts_with("RecvError")
}

/// Maps a failure while reading or writing the remote file.
pub(crate) fn map_remote_io(error: io::Error) -> SftpError {
    match error.kind() {
        io::ErrorKind::BrokenPipe
        | io::ErrorKind::ConnectionReset
        | io::ErrorKind::ConnectionAborted
        | io::ErrorKind::NotConnected
        | io::ErrorKind::UnexpectedEof => SftpError::Closed,
        _ => SftpError::Failed(MSG_TRANSFER),
    }
}

/// Maps a failure of a local file operation.
pub(crate) fn map_local_io(error: io::Error) -> SftpError {
    match error.kind() {
        io::ErrorKind::NotFound => SftpError::NotFound,
        io::ErrorKind::PermissionDenied => SftpError::PermissionDenied,
        io::ErrorKind::AlreadyExists => SftpError::PathExists,
        io::ErrorKind::InvalidInput => SftpError::InvalidPath,
        _ => SftpError::Failed(MSG_LOCAL),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use russh_sftp::protocol::Status;

    fn status(code: StatusCode) -> ClientError {
        ClientError::Status(Status {
            id: 1,
            status_code: code,
            error_message: "server text that names /some/path".to_owned(),
            language_tag: "en".to_owned(),
        })
    }

    #[test]
    fn status_codes_map_to_the_variants() {
        assert_eq!(
            map_client_error(status(StatusCode::NoSuchFile)),
            SftpError::NotFound
        );
        assert_eq!(
            map_client_error(status(StatusCode::PermissionDenied)),
            SftpError::PermissionDenied
        );
        assert_eq!(
            map_client_error(status(StatusCode::NoConnection)),
            SftpError::Closed
        );
        assert_eq!(
            map_client_error(status(StatusCode::ConnectionLost)),
            SftpError::Closed
        );
        assert_eq!(
            map_client_error(status(StatusCode::Failure)),
            SftpError::Failed(MSG_SERVER_FAILURE)
        );
        assert_eq!(
            map_client_error(status(StatusCode::BadMessage)),
            SftpError::Failed(MSG_SERVER_FAILURE)
        );
        assert_eq!(
            map_client_error(status(StatusCode::OpUnsupported)),
            SftpError::Failed(MSG_UNSUPPORTED)
        );
        assert_eq!(
            map_client_error(status(StatusCode::Eof)),
            SftpError::Failed(MSG_BAD_REPLY)
        );
        assert_eq!(
            map_client_error(status(StatusCode::Ok)),
            SftpError::Failed(MSG_BAD_REPLY)
        );
    }

    #[test]
    fn server_text_never_reaches_the_error() {
        let mapped = map_client_error(status(StatusCode::Failure));
        assert!(!mapped.to_string().contains("/some/path"));
    }

    #[test]
    fn transport_failures_map_to_closed_or_failed() {
        let io = ClientError::IO("broken".to_owned());
        assert_eq!(map_client_error(io), SftpError::Closed);
        assert_eq!(
            map_client_error(ClientError::Timeout),
            SftpError::Failed(MSG_TIMEOUT)
        );
        assert_eq!(
            map_client_error(ClientError::Limited("limit".to_owned())),
            SftpError::Failed(MSG_LIMIT)
        );
        assert_eq!(
            map_client_error(ClientError::UnexpectedPacket),
            SftpError::Failed(MSG_BAD_REPLY)
        );
    }

    #[test]
    fn a_stopped_background_task_maps_to_closed() {
        let send = ClientError::UnexpectedBehavior("SendError: channel closed".to_owned());
        let recv = ClientError::UnexpectedBehavior("RecvError: closed".to_owned());
        let other = ClientError::UnexpectedBehavior("something else".to_owned());
        assert_eq!(map_client_error(send), SftpError::Closed);
        assert_eq!(map_client_error(recv), SftpError::Closed);
        assert_eq!(map_client_error(other), SftpError::Failed(MSG_BAD_REPLY));
    }

    #[test]
    fn remote_io_errors_map_by_kind() {
        assert_eq!(
            map_remote_io(io::Error::from(io::ErrorKind::BrokenPipe)),
            SftpError::Closed
        );
        assert_eq!(
            map_remote_io(io::Error::from(io::ErrorKind::UnexpectedEof)),
            SftpError::Closed
        );
        assert_eq!(
            map_remote_io(io::Error::other("server text")),
            SftpError::Failed(MSG_TRANSFER)
        );
    }

    #[test]
    fn local_io_errors_map_by_kind() {
        assert_eq!(
            map_local_io(io::Error::from(io::ErrorKind::NotFound)),
            SftpError::NotFound
        );
        assert_eq!(
            map_local_io(io::Error::from(io::ErrorKind::PermissionDenied)),
            SftpError::PermissionDenied
        );
        assert_eq!(
            map_local_io(io::Error::from(io::ErrorKind::AlreadyExists)),
            SftpError::PathExists
        );
        assert_eq!(
            map_local_io(io::Error::from(io::ErrorKind::InvalidInput)),
            SftpError::InvalidPath
        );
        assert_eq!(
            map_local_io(io::Error::from(io::ErrorKind::Other)),
            SftpError::Failed(MSG_LOCAL)
        );
    }

    #[test]
    fn fixed_messages_name_no_path() {
        let messages = [
            MSG_SERVER_FAILURE,
            MSG_BAD_REPLY,
            MSG_UNSUPPORTED,
            MSG_TIMEOUT,
            MSG_LIMIT,
            MSG_TRANSFER,
            MSG_LOCAL,
            MSG_NOT_A_FILE,
            MSG_TOO_LARGE,
        ];
        for message in messages {
            assert!(!message.contains('/'), "{message} names a path");
            assert!(!message.contains('\\'), "{message} names a path");
        }
    }
}
