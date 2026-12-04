//! The deterministic tests of the fork review gap: a head that arrives on the same handle between the review of the heads
//! and the resolution. Test code only.

use std::fs;

use betterm_sync::RecordId;

use super::devices::new_device;
use super::harness::ITEM_IDS;
use crate::vault::tests::{PASSWORD, TestDir, floor, secret};
use crate::vault::*;
use crate::{Host, HostAuth, ItemId};

fn gap_host(item: ItemId, name: &str) -> Host {
    Host {
        id: item,
        name: name.to_owned(),
        group: None,
        hostname: "gap.example.test".to_owned(),
        port: 22,
        username: None,
        tags: Vec::new(),
        auth: HostAuth::Prompt,
    }
}

/// Every record of a vault's file, as bytes in file order.
fn record_bytes_of(vault: &Vault) -> Vec<Vec<u8>> {
    vault
        .record_bytes()
        .expect("record bytes")
        .into_iter()
        .map(|(_, bytes)| bytes)
        .collect()
}

fn heads_shown(vault: &Vault, item: ItemId) -> Vec<RecordId> {
    vault
        .fork_heads(item)
        .expect("the item is forked")
        .into_iter()
        .map(|head| head.record_id)
        .collect()
}

/// The gap of the fork review: a head that arrives through the folder accept path on the same open handle, between
/// `fork_heads` and `resolve_fork`, changes the heads the caller was shown. `resolve_fork` must refuse with
/// `ForkChanged`, the file must keep the bytes that accept wrote, and the refusal must leave the fork resolvable.
#[test]
fn resolve_fork_after_a_head_arrives_on_the_same_handle_is_fork_changed_and_writes_nothing() {
    let dir = TestDir::new("fork-gap-head");
    let (template, _code) = Vault::create_with_kdf(&dir.vault_path(), secret(PASSWORD), floor())
        .expect("create the template vault");
    let item = ITEM_IDS[0];
    let mut alpha = new_device(&template, dir.other_path("alpha.bmv"), 0x41).expect("alpha");
    let mut beta = new_device(&template, dir.other_path("beta.bmv"), 0x42).expect("beta");
    let mut gamma = new_device(&template, dir.other_path("gamma.bmv"), 0x43).expect("gamma");

    alpha
        .vault
        .put_host(gap_host(item, "alpha"))
        .expect("alpha puts");
    beta.vault
        .put_host(gap_host(item, "beta"))
        .expect("beta puts");
    let beta_bytes = record_bytes_of(&beta.vault);
    let outcomes = alpha
        .vault
        .accept_records(&[beta_bytes[0].as_slice()])
        .expect("accept");
    assert!(matches!(outcomes.as_slice(), [Ok(AcceptOutcome::Accepted)]));

    // The caller reviews the two heads, and chooses the first.
    let seen = heads_shown(&alpha.vault, item);
    assert_eq!(seen.len(), 2);
    let chosen = seen[0];

    // A third head arrives on the same handle before the choice is written.
    gamma
        .vault
        .put_host(gap_host(item, "gamma"))
        .expect("gamma puts");
    let gamma_bytes = record_bytes_of(&gamma.vault);
    let before_accept = fs::read(&alpha.path).expect("read");
    let outcomes = alpha
        .vault
        .accept_records(&[gamma_bytes[0].as_slice()])
        .expect("accept");
    assert!(matches!(outcomes.as_slice(), [Ok(AcceptOutcome::Accepted)]));
    let before_resolve = fs::read(&alpha.path).expect("read");
    assert_ne!(before_accept, before_resolve, "the head reached the file");

    assert_eq!(
        alpha.vault.resolve_fork(item, &seen, chosen),
        Err(VaultError::ForkChanged)
    );
    assert_eq!(
        fs::read(&alpha.path).expect("read"),
        before_resolve,
        "the refused resolution left the file byte-identical"
    );

    // The caller reviews the three heads again and resolves with them.
    let shown = heads_shown(&alpha.vault, item);
    assert_eq!(shown.len(), 3);
    alpha
        .vault
        .resolve_fork(item, &shown, chosen)
        .expect("resolves with the heads now shown");
    assert!(alpha.vault.forked_items().is_empty());
}

/// The same gap with a deletion as the arriving head. The deletion arrives with its parent, in one batch, so that the
/// batch is accepted whole and the device's heads change.
#[test]
fn resolve_fork_after_a_deletion_arrives_on_the_same_handle_is_fork_changed_and_writes_nothing() {
    let dir = TestDir::new("fork-gap-deletion");
    let (template, _code) = Vault::create_with_kdf(&dir.vault_path(), secret(PASSWORD), floor())
        .expect("create the template vault");
    let item = ITEM_IDS[1];
    let mut alpha = new_device(&template, dir.other_path("alpha.bmv"), 0x51).expect("alpha");
    let mut beta = new_device(&template, dir.other_path("beta.bmv"), 0x52).expect("beta");
    let mut gamma = new_device(&template, dir.other_path("gamma.bmv"), 0x53).expect("gamma");

    alpha
        .vault
        .put_host(gap_host(item, "alpha"))
        .expect("alpha puts");
    beta.vault
        .put_host(gap_host(item, "beta"))
        .expect("beta puts");
    let beta_bytes = record_bytes_of(&beta.vault);
    alpha
        .vault
        .accept_records(&[beta_bytes[0].as_slice()])
        .expect("accept");
    let seen = heads_shown(&alpha.vault, item);
    let chosen = seen[1];

    // Gamma puts and then deletes the item. Both records arrive in one batch, and only the deletion is a head.
    gamma
        .vault
        .put_host(gap_host(item, "gamma"))
        .expect("gamma puts");
    gamma.vault.remove_host(item).expect("gamma removes");
    let gamma_bytes = record_bytes_of(&gamma.vault);
    let batch: Vec<&[u8]> = gamma_bytes.iter().map(Vec::as_slice).collect();
    let outcomes = alpha.vault.accept_records(&batch).expect("accept");
    assert!(
        outcomes
            .iter()
            .all(|outcome| matches!(outcome, Ok(AcceptOutcome::Accepted)))
    );
    let before_resolve = fs::read(&alpha.path).expect("read");

    assert_eq!(
        alpha.vault.resolve_fork(item, &seen, chosen),
        Err(VaultError::ForkChanged)
    );
    assert_eq!(
        fs::read(&alpha.path).expect("read"),
        before_resolve,
        "the refused resolution left the file byte-identical"
    );
    assert_eq!(heads_shown(&alpha.vault, item).len(), 3);
}
