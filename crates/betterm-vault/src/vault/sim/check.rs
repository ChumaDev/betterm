//! The invariants of the simulation, read at the fixed point (ARCHITECTURE section 11). Each check reads the records of the
//! devices, their indexes and their views, and the operations the vault acknowledged. None reads a revision number
//! (CLAUDE.md rule 12).
//!
//! A check that the records cannot support is not made. For instance, an acknowledged edit that is still a parent of a
//! later record is "superseded", and that is the only way it can leave the heads: the check does not count it as lost.
//! The checks of the acknowledged puts are in `puts`, and the check of the resolutions is in `resolutions`.

mod puts;
mod resolutions;
#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use betterm_sync::RecordId;

use super::devices::{Ack, Device, Kind};
use super::graph::{Graph, open_all, record_map};
use super::view::{View, views};
use crate::{Body, ItemId, Payload};

/// How many instances of each invariant a fixed point was checked against.
#[derive(Default, Clone, Copy)]
pub(super) struct Checked {
    pub(super) puts: usize,
    pub(super) removals: usize,
    pub(super) resolutions: usize,
    pub(super) equal_heads: usize,
}

/// Checks every invariant at the fixed point. The first violation is returned as text without any body or host name.
pub(super) fn check_fixed_point(devices: &[Device], acks: &[Ack]) -> Result<Checked, String> {
    let payloads = open_all(&devices[0].vault)?;
    let maps: Vec<HashMap<RecordId, Vec<u8>>> =
        devices.iter().map(record_map).collect::<Result<_, _>>()?;
    puts::check_held(&maps, acks)?;
    for (index, map) in maps.iter().enumerate().skip(1) {
        if *map != maps[0] {
            return Err(format!("device {index} holds other records than device 0"));
        }
    }

    let graph = Graph::new(&payloads);
    let items: BTreeSet<[u8; 16]> = payloads.iter().map(|payload| payload.item_id.0).collect();
    let all_views: Vec<BTreeMap<[u8; 16], View>> = devices
        .iter()
        .map(|device| views(&device.vault).map_err(super::devices::text))
        .collect::<Result<_, _>>()?;
    let equal_heads = check_index_heads(devices, &payloads, &items)?;
    let mut checked = Checked {
        equal_heads,
        ..Checked::default()
    };

    // Every device reads the same state for every item (convergence).
    for (index, view) in all_views.iter().enumerate().skip(1) {
        if *view != all_views[0] {
            return Err(format!("device {index} reads another state than device 0"));
        }
    }

    // No tombstone resurrection: an item whose every live record is superseded by a deletion stays removed everywhere.
    for item in &items {
        let deletions: Vec<RecordId> = payloads
            .iter()
            .filter(|payload| payload.item_id.0 == *item && is_deletion(payload))
            .map(|payload| payload.record_id)
            .collect();
        if deletions.is_empty() {
            continue;
        }
        let superseded: HashSet<RecordId> = deletions
            .iter()
            .flat_map(|deletion| graph.ancestors(*deletion))
            .collect();
        let later_edit = payloads.iter().any(|payload| {
            payload.item_id.0 == *item
                && !is_deletion(payload)
                && !superseded.contains(&payload.record_id)
        });
        if later_edit {
            continue;
        }
        checked.removals += 1;
        for (index, view) in all_views.iter().enumerate() {
            if view.get(item) != Some(&View::Removed) {
                return Err(format!(
                    "device {index} shows an item that no later edit touches as present"
                ));
            }
        }
    }

    // Every acknowledged edit is stored, and it is a head or a parent of a later record on every device.
    for ack in acks {
        if !graph.bodies.contains_key(&ack.record) {
            return Err("an acknowledged record is not among the records".to_owned());
        }
    }
    checked.puts = puts::check_heads(devices, &graph, acks)?;

    // A resolution lists the heads its device was shown, and it closes the fork with the chosen body, unless a record
    // outside its history exists.
    for ack in acks.iter().filter(|ack| ack.kind == Kind::Resolve) {
        resolutions::check_resolution(devices, &payloads, &graph, &all_views, ack, &mut checked)?;
    }

    // A device writes a record only for an operation it was asked to perform. Opening and accepting write none (ADR 0012).
    if payloads.len() != acks.len() {
        return Err("a record was written that no operation asked for".to_owned());
    }
    Ok(checked)
}

/// The index of every device holds the heads of the merge definition, and it marks a fork exactly when the heads hold
/// different bodies (ADR 0012). Returns how many items have several heads with equal bodies.
fn check_index_heads(
    devices: &[Device],
    payloads: &[Payload],
    items: &BTreeSet<[u8; 16]>,
) -> Result<usize, String> {
    let mut equal_heads = 0;
    for item in items {
        let id = ItemId(*item);
        let expected = crate::heads(id, payloads).map_err(super::devices::text)?;
        let forked = bodies_differ(payloads, &expected)?;
        if expected.len() > 1 && !forked {
            equal_heads += 1;
        }
        for (index, device) in devices.iter().enumerate() {
            if device.heads_of(id) != Some(expected.as_slice()) {
                return Err(format!(
                    "device {index}: the heads of its index differ from the merge definition"
                ));
            }
            if device.is_forked(id) != forked {
                return Err(format!("device {index}: a fork is marked wrongly"));
            }
        }
    }
    Ok(equal_heads)
}

/// Whether the records `heads` hold different canonical bodies. The bodies are compared as bytes.
fn bodies_differ(payloads: &[Payload], heads: &[betterm_sync::RecordId]) -> Result<bool, String> {
    let mut bodies = Vec::new();
    for payload in payloads
        .iter()
        .filter(|payload| heads.contains(&payload.record_id))
    {
        bodies.push(crate::codec::body_bytes(payload).map_err(super::devices::text)?);
    }
    Ok(bodies
        .windows(2)
        .any(|pair| pair[0].as_slice() != pair[1].as_slice()))
}

fn is_deletion(payload: &Payload) -> bool {
    matches!(payload.body, Body::Tombstone)
}
