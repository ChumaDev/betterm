//! The invariant of the resolutions (ARCHITECTURE section 11): a resolution lists the heads its device was shown, and it
//! closes the fork with the chosen body, unless a record outside its history exists. Test code only.

use std::collections::BTreeMap;

use super::super::devices::{Ack, Device};
use super::super::graph::Graph;
use super::super::view::View;
use super::Checked;
use crate::Payload;

pub(super) fn check_resolution(
    devices: &[Device],
    payloads: &[Payload],
    graph: &Graph,
    all_views: &[BTreeMap<[u8; 16], View>],
    ack: &Ack,
    checked: &mut Checked,
) -> Result<(), String> {
    let parents = graph
        .parents
        .get(&ack.record)
        .ok_or_else(|| "a resolution is not among the records".to_owned())?;
    let mut listed = parents.clone();
    listed.sort_by_key(|id| id.0);
    let mut shown = ack.seen_heads.clone();
    shown.sort_by_key(|id| id.0);
    if listed != shown {
        return Err("a resolution does not list the heads its device was shown".to_owned());
    }
    let chosen = ack
        .chosen
        .ok_or_else(|| "a resolution has no chosen head".to_owned())?;
    let chosen_view = match graph.bodies.get(&chosen) {
        Some(Some(body)) => View::Live(body.clone()),
        Some(None) => View::Removed,
        None => return Err("the chosen head is not among the records".to_owned()),
    };
    let history = graph.ancestors(ack.record);
    let outside_history = payloads.iter().any(|payload| {
        payload.item_id == ack.item
            && payload.record_id != ack.record
            && !history.contains(&payload.record_id)
    });
    if outside_history {
        return Ok(());
    }
    checked.resolutions += 1;
    for (index, device) in devices.iter().enumerate() {
        let closed = device.heads_of(ack.item) == Some(std::slice::from_ref(&ack.record));
        let shows = all_views[index].get(&ack.item.0) == Some(&chosen_view);
        if !closed || !shows {
            return Err(format!(
                "device {index} does not close a resolution with the chosen body"
            ));
        }
    }
    Ok(())
}
