//! Property tests of `heads` (ADR 0007, Forks and resolution; CLAUDE.md rule 3).
//!
//! The number of random cases comes from `BETTERM_MERGE_CASES` (default 256). The nightly job sets a larger
//! number. The generator is a small seeded xorshift, so a failing case replays from its seed.

use super::*;
use crate::{Body, ItemType, Payload};

fn cases() -> u64 {
    std::env::var("BETTERM_MERGE_CASES")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(256)
}

struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    fn below(&mut self, bound: usize) -> usize {
        (self.next() % bound as u64) as usize
    }
}

fn record(index: usize, item: u8, parents: Vec<RecordId>) -> Payload {
    let mut id = [0u8; 16];
    id[..8].copy_from_slice(&(index as u64 + 1).to_be_bytes());
    id[8] = item;
    Payload {
        record_id: RecordId(id),
        item_id: ItemId([item; 16]),
        item_type: ItemType::Group,
        parents,
        revision: index as u64,
        body: Body::Tombstone,
    }
}

/// A random acyclic set of `count` records of item `item`. Each record lists some earlier records as parents,
/// sorted and without repeats, as the index requires.
fn random_item(rng: &mut Rng, count: usize, item: u8) -> Vec<Payload> {
    let mut out: Vec<Payload> = Vec::with_capacity(count);
    for index in 0..count {
        let mut parents: Vec<RecordId> = Vec::new();
        if index > 0 {
            let wanted = rng.below(3.min(index) + 1);
            for _ in 0..wanted {
                let pick = out[rng.below(index)].record_id;
                if !parents.contains(&pick) {
                    parents.push(pick);
                }
            }
            parents.sort_by_key(|id| id.0);
        }
        out.push(record(index, item, parents));
    }
    out
}

/// The heads by the definition: the records that no record of the same item lists as a parent.
fn heads_by_definition(payloads: &[Payload], item: u8) -> Vec<RecordId> {
    let own: Vec<&Payload> = payloads
        .iter()
        .filter(|p| p.item_id == ItemId([item; 16]))
        .collect();
    let mut expected: Vec<RecordId> = own
        .iter()
        .map(|p| p.record_id)
        .filter(|id| !own.iter().any(|other| other.parents.contains(id)))
        .collect();
    expected.sort_by_key(|id| id.0);
    expected
}

fn shuffle<T>(rng: &mut Rng, items: &mut [T]) {
    for i in (1..items.len()).rev() {
        let j = rng.below(i + 1);
        items.swap(i, j);
    }
}

#[test]
fn heads_is_empty_for_an_item_with_no_records() {
    let payloads = vec![record(0, 1, Vec::new())];
    assert_eq!(heads(ItemId([9; 16]), &payloads), Ok(Vec::new()));
    assert_eq!(heads(ItemId([9; 16]), &[]), Ok(Vec::new()));
}

#[test]
fn heads_match_the_definition_and_drop_no_record() {
    for case in 0..cases() {
        let mut rng = Rng::new(case + 1);
        let count = 1 + rng.below(12);
        let payloads = random_item(&mut rng, count, 1);
        let found = heads(ItemId([1; 16]), &payloads).expect("heads");
        assert_eq!(found, heads_by_definition(&payloads, 1), "case {case}");

        // No record is dropped: every record is a head or the parent of a record of the same item.
        let listed: Vec<RecordId> = payloads
            .iter()
            .flat_map(|p| p.parents.iter().copied())
            .collect();
        for payload in &payloads {
            let is_head = found.contains(&payload.record_id);
            assert!(
                is_head || listed.contains(&payload.record_id),
                "case {case}: a record is lost"
            );
        }
    }
}

#[test]
fn heads_do_not_depend_on_the_order_of_the_payloads() {
    // `Payload` is not Clone (CLAUDE.md rule 11), so the same records are rebuilt from the same seed and shuffled.
    for case in 0..cases() {
        let seed = case + 1_000;
        let count = 1 + Rng::new(seed).below(12);
        let payloads = random_item(&mut Rng::new(seed), count, 1);
        let first = heads(ItemId([1; 16]), &payloads).expect("heads");
        let mut shuffled = random_item(&mut Rng::new(seed), count, 1);
        shuffle(&mut Rng::new(seed ^ 0xABCD), &mut shuffled);
        assert_eq!(
            heads(ItemId([1; 16]), &shuffled).expect("heads"),
            first,
            "case {case}"
        );
    }
}

#[test]
fn a_resolution_record_with_every_head_as_parent_leaves_one_head() {
    for case in 0..cases() {
        let mut rng = Rng::new(case + 2_000);
        let count = 2 + rng.below(10);
        let mut payloads = random_item(&mut rng, count, 1);
        let forked = heads(ItemId([1; 16]), &payloads).expect("heads");
        if forked.len() < 2 {
            continue;
        }
        let resolution = record(count + 1, 1, forked.clone());
        let resolution_id = resolution.record_id;
        payloads.push(resolution);
        assert_eq!(
            heads(ItemId([1; 16]), &payloads).expect("heads"),
            vec![resolution_id],
            "case {case}"
        );
    }
}

#[test]
fn records_of_other_items_do_not_change_the_heads() {
    for case in 0..cases() {
        let mut rng = Rng::new(case + 3_000);
        let count = 1 + rng.below(10);
        let mut payloads = random_item(&mut rng, count, 1);
        let before = heads(ItemId([1; 16]), &payloads).expect("heads");
        let extra = 1 + rng.below(6);
        let other = random_item(&mut rng, extra, 2);
        payloads.extend(other);
        assert_eq!(
            heads(ItemId([1; 16]), &payloads).expect("heads"),
            before,
            "case {case}"
        );
    }
}

#[test]
fn a_record_id_that_appears_twice_is_an_integrity_error() {
    let payloads = vec![record(0, 1, Vec::new()), record(0, 1, Vec::new())];
    assert_eq!(
        heads(ItemId([1; 16]), &payloads),
        Err(VaultError::Integrity)
    );
}
