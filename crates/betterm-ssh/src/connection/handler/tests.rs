use super::*;
use crate::host_key::{UNIT_KEY_FINGERPRINT, UNIT_KEY_LINE};

/// Answers every presented key with one fixed status.
struct Fixed(HostKeyStatus);

impl HostKeyVerifier for Fixed {
    fn verify(&self, _host: &str, _port: u16, _presented: &HostKey) -> HostKeyStatus {
        self.0.clone()
    }
}

/// Runs the handler's key check on the fixture key. Returns whether the key was accepted and the reason
/// recorded for a refusal.
async fn check_with(status: HostKeyStatus) -> (bool, Option<SshError>) {
    let refusal: Refusal = Arc::new(Mutex::new(None));
    let mut handler = ClientHandler::new(
        "unit.invalid".to_owned(),
        2222,
        Arc::new(Fixed(status)),
        Arc::clone(&refusal),
    );
    let key = russh::keys::PublicKey::from_openssh(UNIT_KEY_LINE).expect("fixture key parses");
    let presented = russh::keys::PublicKeyOrCertificate::PublicKey {
        key,
        hash_alg: None,
    };
    let accepted = handler
        .check_server_key(&presented)
        .await
        .expect("the check itself does not fail");
    let recorded = refusal.lock().expect("refusal lock").clone();
    (accepted, recorded)
}

#[tokio::test]
async fn a_trusted_key_is_accepted_without_a_refusal() {
    assert_eq!(check_with(HostKeyStatus::Trusted).await, (true, None));
}

#[tokio::test]
async fn an_unknown_key_is_refused_with_its_fingerprint() {
    let status = HostKeyStatus::Unknown {
        fingerprint: UNIT_KEY_FINGERPRINT.to_owned(),
    };
    assert_eq!(
        check_with(status).await,
        (
            false,
            Some(SshError::HostKeyUnknown {
                fingerprint: UNIT_KEY_FINGERPRINT.to_owned()
            })
        )
    );
}

#[tokio::test]
async fn an_unknown_verdict_naming_another_key_is_rejected() {
    let status = HostKeyStatus::Unknown {
        fingerprint: "SHA256:someone-else".to_owned(),
    };
    assert_eq!(
        check_with(status).await,
        (false, Some(SshError::HostKeyRejected))
    );
}

#[tokio::test]
async fn a_changed_key_is_refused_as_changed() {
    let status = HostKeyStatus::Changed {
        expected_fingerprint: "SHA256:stored".to_owned(),
    };
    assert_eq!(
        check_with(status).await,
        (
            false,
            Some(SshError::HostKeyChanged {
                fingerprint: UNIT_KEY_FINGERPRINT.to_owned()
            })
        )
    );
}

#[tokio::test]
async fn a_rejected_key_is_refused() {
    assert_eq!(
        check_with(HostKeyStatus::Reject).await,
        (false, Some(SshError::HostKeyRejected))
    );
}
