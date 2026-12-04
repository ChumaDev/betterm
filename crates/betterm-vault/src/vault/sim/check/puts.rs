//! The invariants of the acknowledged puts (ARCHITECTURE section 11): every device holds each acknowledged put with the same
//! bytes, and it is a head or a parent of a later record on every device. Test code only.

use std::collections::HashMap;

use betterm_sync::RecordId;

use super::super::devices::{Ack, Device, Kind};
use super::super::graph::Graph;

/// Every device holds each acknowledged put, with the bytes device 0 holds for it. A missing record is named as the
/// edit it is, not left to the difference of the record sets.
pub(super) fn check_held(maps: &[HashMap<RecordId, Vec<u8>>], acks: &[Ack]) -> Result<(), String> {
    for ack in acks.iter().filter(|ack| ack.kind == Kind::Put) {
        for (index, map) in maps.iter().enumerate() {
            match (map.get(&ack.record), maps[0].get(&ack.record)) {
                (None, _) => {
                    return Err(format!("device {index} does not hold an acknowledged edit"));
                }
                (Some(bytes), Some(reference)) if bytes != reference => {
                    return Err(format!(
                        "device {index} holds other bytes for an acknowledged edit"
                    ));
                }
                _ => {}
            }
        }
    }
    Ok(())
}

/// Every acknowledged put is a head on every device, or a parent of a later record. Returns the number of puts checked.
pub(super) fn check_heads(
    devices: &[Device],
    graph: &Graph,
    acks: &[Ack],
) -> Result<usize, String> {
    let mut count = 0;
    for ack in acks.iter().filter(|ack| ack.kind == Kind::Put) {
        count += 1;
        let superseded = graph.listed.contains(&ack.record);
        for (index, device) in devices.iter().enumerate() {
            let is_head = device
                .heads_of(ack.item)
                .is_some_and(|heads| heads.contains(&ack.record));
            if !is_head && !superseded {
                return Err(format!("device {index} lost an acknowledged edit"));
            }
        }
    }
    Ok(count)
}
