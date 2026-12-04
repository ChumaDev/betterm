//! Tests of the check of the acknowledged puts. A fixed point where every device holds the edit passes, and one where a
//! device lacks it, or holds other bytes for it, fails. The devices are real vaults in a test directory. Test code only.

use std::collections::HashMap;

use super::super::devices::{Ack, Device, Kind, new_device};
use super::super::generator::canonical_host;
use super::super::graph::open_all;
use super::super::harness::{DEVICES, ITEM_IDS, WRITERS};
use super::bodies_differ;
use super::check_fixed_point;
use super::puts::check_held;
use crate::vault::tests::{PASSWORD, TestDir, floor, secret};
use crate::vault::*;

/// The devices of the simulation on one template vault in `dir`. Each device has its own file, and no record.
fn devices_in(dir: &TestDir) -> Vec<Device> {
    let (template, _code) = Vault::create_with_kdf(&dir.vault_path(), secret(PASSWORD), floor())
        .expect("create the template vault");
    (0..DEVICES)
        .map(|index| {
            let path = dir.other_path(&format!("device-{index}.bmv"));
            new_device(&template, path, WRITERS[index]).expect("a device")
        })
        .collect()
}

/// Device 0 puts one host, and returns the acknowledged put of the record it wrote.
fn put_on_first(devices: &mut [Device]) -> Ack {
    let item = ITEM_IDS[0];
    devices[0]
        .vault
        .put_host(canonical_host(item))
        .expect("device 0 puts");
    let record = devices[0]
        .vault
        .records
        .last()
        .expect("the put wrote a record")
        .record_id;
    Ack {
        kind: Kind::Put,
        item,
        record,
        seen_heads: Vec::new(),
        chosen: None,
    }
}

/// The bytes of every record of a device, in file order.
fn bytes_of(device: &Device) -> Vec<Vec<u8>> {
    device
        .vault
        .record_bytes()
        .expect("record bytes")
        .into_iter()
        .map(|(_, bytes)| bytes)
        .collect()
}

/// Hands the records to `to`, which must accept each one as new.
fn hand_over(bytes: &[Vec<u8>], to: &mut Device) {
    for outcome in to.vault.accept_records(bytes).expect("accept") {
        assert!(matches!(outcome, Ok(AcceptOutcome::Accepted)));
    }
}

#[test]
fn a_fixed_point_where_every_device_holds_the_acknowledged_put_passes() {
    let dir = TestDir::new("check-put-held");
    let mut devices = devices_in(&dir);
    let ack = put_on_first(&mut devices);
    let bytes = bytes_of(&devices[0]);
    for device in devices.iter_mut().skip(1) {
        hand_over(&bytes, device);
    }
    let checked = check_fixed_point(&devices, &[ack]).expect("every device holds the put");
    assert_eq!(checked.puts, 1);
}

#[test]
fn a_fixed_point_where_a_device_lacks_the_acknowledged_put_fails() {
    let dir = TestDir::new("check-put-missing");
    let mut devices = devices_in(&dir);
    let ack = put_on_first(&mut devices);
    let bytes = bytes_of(&devices[0]);
    hand_over(&bytes, &mut devices[1]);
    let message = check_fixed_point(&devices, &[ack])
        .err()
        .expect("a device without the edit must fail the check");
    assert_eq!(message, "device 2 does not hold an acknowledged edit");
}

#[test]
fn a_device_with_other_bytes_for_the_acknowledged_put_fails_the_check() {
    let dir = TestDir::new("check-put-bytes");
    let mut devices = devices_in(&dir);
    let ack = put_on_first(&mut devices);
    let record = ack.record;
    let maps = [
        HashMap::from([(record, vec![1u8])]),
        HashMap::from([(record, vec![2u8])]),
    ];
    let message = check_held(&maps, &[ack]).expect_err("other bytes must fail the check");
    assert_eq!(
        message,
        "device 1 holds other bytes for an acknowledged edit"
    );
}

/// Two puts of the same body are one version, and a put of another body is a different one. The sim scenario reaches
/// only equal bodies at its fixed point, so this test is the one that tells the two apart.
#[test]
fn the_check_tells_equal_bodies_from_different_ones() {
    let dir = TestDir::new("check-bodies");
    let mut devices = devices_in(&dir);
    let item = ITEM_IDS[0];
    let mut renamed = canonical_host(item);
    renamed.name = "renamed".to_owned();
    let mut ids = Vec::new();
    for host in [canonical_host(item), canonical_host(item), renamed] {
        devices[0]
            .vault
            .put_host(host)
            .expect("the put is accepted");
        ids.push(
            devices[0]
                .vault
                .records
                .last()
                .expect("the put wrote a record")
                .record_id,
        );
    }
    let payloads = open_all(&devices[0].vault).expect("the records open");
    assert!(!bodies_differ(&payloads, &[ids[0], ids[1]]).expect("the bodies compare"));
    assert!(bodies_differ(&payloads, &[ids[0], ids[2]]).expect("the bodies compare"));
}
