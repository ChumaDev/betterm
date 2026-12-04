use betterm_crypto::CryptoError;
use betterm_sftp::SftpError;
use betterm_ssh::SshError;
use betterm_vault::VaultError;
use serde_json::json;

use super::*;

#[test]
fn every_sftp_error_maps_to_its_contract_code_with_no_detail() {
    let cases = [
        (SftpError::NotFound, "not-found"),
        (SftpError::PathExists, "path-exists"),
        (SftpError::PermissionDenied, "permission-denied"),
        (SftpError::Closed, "sftp-closed"),
        (SftpError::InvalidPath, "invalid-path"),
        (SftpError::Failed("a fixed phrase"), "sftp-failed"),
    ];
    for (error, code) in cases {
        let mapped = CoreError::from(error);
        assert_eq!(mapped.code().as_str(), code);
        assert_eq!(mapped.detail(), None);
    }
}

#[test]
fn an_ssh_error_from_an_sftp_open_keeps_its_host_key_mapping() {
    let unknown = CoreError::from(SftpError::Ssh(SshError::HostKeyUnknown {
        fingerprint: "SHA256:abc".to_owned(),
    }));
    assert_eq!(unknown.code(), ErrorCode::HostKeyUnknown);
    assert_eq!(unknown.detail(), Some("SHA256:abc"));
    let refused = CoreError::from(SftpError::Ssh(SshError::AuthFailed));
    assert_eq!(refused.code(), ErrorCode::AuthFailed);
    assert_eq!(refused.detail(), None);
}

#[test]
fn every_ssh_error_maps_to_its_contract_code() {
    let cases = [
        (
            SshError::HostKeyUnknown {
                fingerprint: "SHA256:x".to_owned(),
            },
            ErrorCode::HostKeyUnknown,
        ),
        (
            SshError::HostKeyChanged {
                fingerprint: "SHA256:x".to_owned(),
            },
            ErrorCode::HostKeyChanged,
        ),
        (SshError::HostKeyRejected, ErrorCode::HostKeyRejected),
        (SshError::AuthFailed, ErrorCode::AuthFailed),
        (SshError::Unreachable, ErrorCode::Unreachable),
        (SshError::Protocol, ErrorCode::Unreachable),
        (SshError::Closed, ErrorCode::SessionClosed),
        (SshError::InvalidKey, ErrorCode::InvalidInput),
        (SshError::InvalidInput, ErrorCode::InvalidInput),
    ];
    for (error, code) in cases {
        assert_eq!(CoreError::from(error).code(), code);
    }
}

#[test]
fn host_key_unknown_and_changed_carry_the_presented_fingerprint() {
    let unknown = CoreError::from(SshError::HostKeyUnknown {
        fingerprint: "SHA256:abc".to_owned(),
    });
    assert_eq!(unknown.detail(), Some("SHA256:abc"));
    let changed = CoreError::from(SshError::HostKeyChanged {
        fingerprint: "SHA256:abc".to_owned(),
    });
    assert_eq!(changed.code(), ErrorCode::HostKeyChanged);
    assert_eq!(changed.detail(), Some("SHA256:abc"));
}

#[test]
fn host_key_rejected_maps_to_its_own_code_with_no_detail() {
    let rejected = CoreError::from(SshError::HostKeyRejected);
    assert_eq!(rejected.code(), ErrorCode::HostKeyRejected);
    assert_eq!(rejected.code().as_str(), "host-key-rejected");
    assert_ne!(rejected.code(), ErrorCode::HostKeyChanged);
    assert_eq!(rejected.detail(), None);
    assert_eq!(
        serde_json::to_value(&rejected).expect("serializes"),
        json!({ "code": "host-key-rejected", "detail": null })
    );
}

#[test]
fn errors_without_a_fingerprint_carry_no_detail() {
    assert_eq!(CoreError::from(SshError::AuthFailed).detail(), None);
    assert_eq!(CoreError::from(SshError::Unreachable).detail(), None);
    assert_eq!(CoreError::from(SshError::Protocol).detail(), None);
    assert_eq!(CoreError::from(SshError::HostKeyRejected).detail(), None);
}

#[test]
fn the_serialized_shape_is_code_and_detail() {
    let unknown = CoreError::new(ErrorCode::HostKeyUnknown, Some("SHA256:abc".to_owned()));
    assert_eq!(
        serde_json::to_value(&unknown).expect("serializes"),
        json!({ "code": "host-key-unknown", "detail": "SHA256:abc" })
    );
    let plain = CoreError::of(ErrorCode::NotFound);
    assert_eq!(
        serde_json::to_value(&plain).expect("serializes"),
        json!({ "code": "not-found", "detail": null })
    );
}

#[test]
fn every_code_serializes_as_its_contract_string() {
    let codes = [
        ErrorCode::HostKeyUnknown,
        ErrorCode::HostKeyChanged,
        ErrorCode::HostKeyRejected,
        ErrorCode::AuthFailed,
        ErrorCode::Unreachable,
        ErrorCode::SessionClosed,
        ErrorCode::NotFound,
        ErrorCode::InvalidInput,
        ErrorCode::NotImplemented,
        ErrorCode::SftpFailed,
        ErrorCode::PathExists,
        ErrorCode::PermissionDenied,
        ErrorCode::SftpClosed,
        ErrorCode::InvalidPath,
        ErrorCode::VaultLocked,
        ErrorCode::VaultAbsent,
        ErrorCode::VaultExists,
        ErrorCode::VaultBusy,
        ErrorCode::WrongPassword,
        ErrorCode::RecoveryInvalid,
        ErrorCode::VaultIntegrity,
        ErrorCode::VaultFork,
        ErrorCode::ForkChanged,
        ErrorCode::VaultIo,
    ];
    for code in codes {
        assert_eq!(
            serde_json::to_value(code).expect("serializes"),
            json!(code.as_str())
        );
    }
    // The contract strings are unique, so no two codes share one.
    let strings: std::collections::BTreeSet<&str> =
        codes.iter().map(|code| code.as_str()).collect();
    assert_eq!(strings.len(), codes.len());
}

#[test]
fn every_vault_error_maps_to_its_code_with_no_detail() {
    let cases = [
        (VaultError::NotImplemented, "not-implemented"),
        (VaultError::WrongPassword, "wrong-password"),
        (VaultError::RecoveryInvalid, "recovery-invalid"),
        (VaultError::NotFound, "not-found"),
        (VaultError::InUse, "invalid-input"),
        (VaultError::AlreadyExists, "vault-exists"),
        (VaultError::Busy, "vault-busy"),
        (VaultError::Fork, "vault-fork"),
        (VaultError::ForkChanged, "fork-changed"),
        (VaultError::NotForked, "invalid-input"),
        (VaultError::HeadNotSeen, "invalid-input"),
        (VaultError::Io(std::io::ErrorKind::Other), "vault-io"),
        (VaultError::Format, "vault-integrity"),
        (VaultError::Integrity, "vault-integrity"),
        (VaultError::Crypto(CryptoError::RandomSource), "vault-io"),
        (
            VaultError::Crypto(CryptoError::MacMismatch),
            "vault-integrity",
        ),
    ];
    for (error, code) in cases {
        let mapped = CoreError::from(error);
        assert_eq!(mapped.code().as_str(), code);
        assert_eq!(mapped.detail(), None);
    }
}

#[test]
fn the_message_names_the_code_and_never_the_detail() {
    let error = CoreError::new(ErrorCode::HostKeyUnknown, Some("SHA256:abc".to_owned()));
    assert_eq!(error.to_string(), "backend error: host-key-unknown");
}
