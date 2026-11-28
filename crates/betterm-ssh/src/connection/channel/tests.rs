use super::*;

#[test]
fn channel_errors_map_to_closed_or_protocol() {
    assert_eq!(map_channel_error(RusshError::HUP), SshError::Closed);
    assert_eq!(map_channel_error(RusshError::Version), SshError::Protocol);
    assert_eq!(
        map_channel_error(RusshError::Inconsistent),
        SshError::Closed
    );
}
