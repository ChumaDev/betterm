//! Tests of header selection (ADR 0011, D3). The exhaustive check covers every small header set, with every subset of
//! it as the visible set.

use super::*;

fn id(n: u8) -> HeaderId {
    HeaderId([n; 16])
}

fn writer(n: u8) -> WriterId {
    WriterId::from_bytes([n; 16])
}

fn header(n: u8, by: u8, parents: &[u8], epoch: u32) -> HeaderMeta {
    HeaderMeta {
        id: id(n),
        writer: writer(by),
        parents: parents.iter().map(|&p| id(p)).collect(),
        key_epoch: epoch,
    }
}

#[test]
fn no_visible_header_selects_nothing() {
    assert_eq!(select_header(&[]), Ok(Selection::None));
}

#[test]
fn genesis_alone_is_selected() {
    assert_eq!(
        select_header(&[header(1, 1, &[], 0)]),
        Ok(Selection::Selected(id(1)))
    );
}

#[test]
fn a_successor_replaces_its_parent() {
    let headers = [header(1, 1, &[], 0), header(2, 1, &[1], 0)];
    assert_eq!(select_header(&headers), Ok(Selection::Selected(id(2))));
}

#[test]
fn between_two_forks_the_higher_writer_wins() {
    let headers = [
        header(1, 1, &[], 0),
        header(2, 1, &[1], 0),
        header(3, 2, &[1], 0),
    ];
    assert_eq!(select_header(&headers), Ok(Selection::Selected(id(3))));
}

#[test]
fn the_winner_does_not_depend_on_the_order_of_the_headers() {
    let headers = [
        header(1, 1, &[], 0),
        header(2, 1, &[1], 0),
        header(3, 2, &[1], 0),
    ];
    let reversed: Vec<HeaderMeta> = headers.iter().rev().cloned().collect();
    assert_eq!(select_header(&reversed), select_header(&headers));
}

#[test]
fn a_higher_epoch_beats_a_higher_writer() {
    let headers = [
        header(1, 9, &[], 0),
        header(2, 1, &[1], 1),
        header(3, 9, &[1], 0),
    ];
    assert_eq!(select_header(&headers), Ok(Selection::Selected(id(2))));
}

#[test]
fn a_header_with_a_missing_ancestor_waits() {
    // Writer 1 wrote header 1 and then header 2, which names 1. Header 3 is writer 2's successor of 2. Only 0, 2 and 3
    // are visible, so 2 and 3 wait for 1. The device uses 0. This is the counterexample the model found.
    let headers = [
        header(0, 1, &[], 0),
        header(2, 1, &[1], 0),
        header(3, 2, &[2], 0),
    ];
    assert_eq!(select_header(&headers), Ok(Selection::Selected(id(0))));
}

#[test]
fn a_header_that_names_only_missing_headers_is_never_usable() {
    assert_eq!(select_header(&[header(1, 1, &[9], 0)]), Ok(Selection::None));
}

#[test]
fn a_header_that_names_itself_is_never_usable() {
    assert_eq!(select_header(&[header(1, 1, &[1], 0)]), Ok(Selection::None));
}

#[test]
fn a_cycle_is_never_usable() {
    let headers = [header(1, 1, &[2], 0), header(2, 2, &[1], 0)];
    assert_eq!(select_header(&headers), Ok(Selection::None));
}

#[test]
fn two_leaves_of_one_writer_are_refused() {
    let headers = [
        header(0, 1, &[], 0),
        header(1, 1, &[0], 0),
        header(2, 1, &[0], 0),
    ];
    assert_eq!(
        select_header(&headers),
        Err(SelectError::TwoLeavesOfOneWriter)
    );
}

#[test]
fn a_repeated_id_is_refused() {
    let headers = [header(1, 1, &[], 0), header(1, 2, &[], 0)];
    assert_eq!(select_header(&headers), Err(SelectError::DuplicateId));
}

/// Every header set of up to four headers. Header `i` has id `i + 1`, one of two writers, one of two epochs that never
/// falls below the epoch of a parent, and any subset of the earlier headers as parents.
fn all_header_sets(n: usize) -> Vec<Vec<HeaderMeta>> {
    let mut sets: Vec<Vec<HeaderMeta>> = vec![Vec::new()];
    for i in 0..n {
        let mut next: Vec<Vec<HeaderMeta>> = Vec::new();
        for partial in &sets {
            for by in [1u8, 2] {
                for epoch in [0u32, 1] {
                    for mask in 0..(1u32 << i) {
                        let parent_slots: Vec<usize> =
                            (0..i).filter(|&k| mask >> k & 1 == 1).collect();
                        if parent_slots.iter().any(|&k| partial[k].key_epoch > epoch) {
                            continue;
                        }
                        let mut set = partial.clone();
                        set.push(HeaderMeta {
                            id: id(i as u8 + 1),
                            writer: writer(by),
                            parents: parent_slots.iter().map(|&k| partial[k].id).collect(),
                            key_epoch: epoch,
                        });
                        next.push(set);
                    }
                }
            }
        }
        sets = next;
    }
    sets
}

/// A header is usable when it is visible and every header it names is usable. Naive fixed point, for the check only.
fn usable_reference(list: &[HeaderMeta]) -> Vec<bool> {
    let mut usable = vec![false; list.len()];
    for _ in 0..=list.len() {
        for (i, header) in list.iter().enumerate() {
            let parents_usable = header.parents.iter().all(|parent| {
                list.iter()
                    .enumerate()
                    .any(|(k, other)| other.id == *parent && usable[k])
            });
            if !usable[i] && parents_usable {
                usable[i] = true;
            }
        }
    }
    usable
}

fn leaves_reference(list: &[HeaderMeta], usable: &[bool]) -> Vec<bool> {
    (0..list.len())
        .map(|i| {
            usable[i]
                && !list
                    .iter()
                    .enumerate()
                    .any(|(k, other)| usable[k] && other.parents.contains(&list[i].id))
        })
        .collect()
}

/// The outcomes the enumeration reached, so the test proves that every branch ran.
#[derive(Default)]
struct Reached {
    selected: usize,
    none: usize,
    two_leaves: usize,
}

fn check(list: &[HeaderMeta], reached: &mut Reached) {
    let reversed: Vec<HeaderMeta> = list.iter().rev().cloned().collect();
    let result = select_header(list);
    assert_eq!(
        select_header(&reversed),
        result,
        "the order of the headers matters"
    );

    let usable = usable_reference(list);
    let leaves = leaves_reference(list, &usable);
    let max_usable = (0..list.len())
        .filter(|&i| usable[i])
        .map(|i| list[i].key_epoch)
        .max();
    let repeated = {
        let mut writers: Vec<WriterId> = (0..list.len())
            .filter(|&i| leaves[i])
            .map(|i| list[i].writer)
            .collect();
        writers.sort();
        writers.windows(2).any(|pair| pair[0] == pair[1])
    };

    match result {
        Ok(Selection::Selected(selected)) => {
            reached.selected += 1;
            let i = list
                .iter()
                .position(|h| h.id == selected)
                .unwrap_or_else(|| panic!("the selected header is visible"));
            assert!(leaves[i], "the selected header is a leaf");
            assert_eq!(
                Some(list[i].key_epoch),
                max_usable,
                "the selected header has the highest usable epoch"
            );
            for (k, &leaf) in leaves.iter().enumerate() {
                if leaf && list[k].key_epoch == list[i].key_epoch {
                    assert!(
                        list[k].writer <= list[i].writer,
                        "a leaf of the top epoch has a higher writer"
                    );
                }
            }
            assert!(!repeated, "a selection implies one leaf per writer");
        }
        Ok(Selection::None) => {
            reached.none += 1;
            assert_eq!(
                max_usable, None,
                "nothing is selected only when nothing is usable"
            );
        }
        Err(SelectError::TwoLeavesOfOneWriter) => {
            reached.two_leaves += 1;
            assert!(repeated, "the error names a real repeat");
        }
        Err(SelectError::DuplicateId) => panic!("the enumeration uses distinct ids"),
    }
}

#[test]
fn every_small_header_set_obeys_the_rules() {
    let mut reached = Reached::default();
    for n in 1..=4usize {
        for set in all_header_sets(n) {
            for visible in 0..(1u32 << n) {
                let list: Vec<HeaderMeta> = (0..n)
                    .filter(|&i| visible >> i & 1 == 1)
                    .map(|i| set[i].clone())
                    .collect();
                check(&list, &mut reached);
            }
        }
    }
    assert!(reached.selected > 0, "some set selects a header");
    assert!(reached.none > 0, "some set selects nothing");
    assert!(
        reached.two_leaves > 0,
        "some set has two leaves of one writer"
    );
}

#[test]
fn leaf_ids_are_the_usable_leaves_in_order() {
    let headers = [
        header(1, 1, &[], 0),
        header(2, 1, &[1], 0),
        header(3, 2, &[1], 0),
    ];
    let mut expected = vec![id(2), id(3)];
    expected.sort();
    assert_eq!(leaf_ids(&headers), Ok(expected));
    // A header whose ancestor is missing is not usable, so it is not a leaf either.
    assert_eq!(leaf_ids(&[header(5, 1, &[9], 0)]), Ok(Vec::new()));
}
