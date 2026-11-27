//! Exhaustive check of the folder-backend sync protocol.
//!
//! The model follows ADR 0005 (header identity and key epochs), ADR 0006 (rotation,
//! header fork and the epoch rules) and ADR 0007 (records, heads, forks, the
//! high-water marks and the header tie-break). It is a finite model:
//!
//! * two devices, DevA and DevB, with writer identifiers A < B;
//! * one item, with at most MAX_EDITS edits per device. The brief allows two. The
//!   default run uses one, because two edits together with fork resolutions exceed
//!   the memory budget of the checker (measured in the report);
//! * a folder backend: a file reaches the other device only through a sync step of
//!   that device, in any order and after any delay;
//! * at most one rotation (epoch 0 to epoch 1) in total. The rotation writes the
//!   epoch-1 copy of the item's single head, then commits a header at epoch 1;
//! * header commits on the same epoch (password changes), at most once per base
//!   revision per device. Two such commits on one base give two header files with
//!   the same header_revision, which is the header fork of ADR 0006.
//!
//! Bounds that the brief does not state, added so that the state space is finite:
//! at most one fork resolution per device, at most two rotation writes in total
//! (the second one is a restart after an aborted commit), and header revisions up
//! to MAX_HEADER_REVISION. These cut behaviour. The array sizes are derived from the
//! bounds, so the record and header arrays can never fill up.
//!
//! Modelling choices where the ADRs leave the point open:
//!
//! * Quiescence is "every file visible to both devices and no rotation attempt in
//!   flight". An attempt in flight has a pending re-listing (ADR 0006 step 4), which
//!   is pending sync. Without this rule, a rotation that wrote its record and stopped
//!   would be a quiescent state with an orphan, a two-step counterexample.
//! * The rotation commit re-lists the folder. If the epoch-0 heads have moved from
//!   the single head the epoch-1 copy was written from, the attempt aborts (ADR 0006
//!   step 4 and ADR 0007 open detail 19). The epoch-1 copy stays as an orphan
//!   (ADR 0006, Orphans) and the attempt restarts later.
//! * Header selection is the rule of the brief: among the visible headers at or
//!   above the high-water mark, the highest header_revision wins, and the higher
//!   writer identifier wins a tie. The password-based candidate test of ADR 0007
//!   (Header fork, steps 1 to 4), the write refusal during a fork (step 1), the
//!   header MAC checks and the local unlock cache are not modelled.
//! * A record of the other epoch is not used for heads. A record of an earlier
//!   epoch is superseded history, and a record of a later epoch is pending.
//!
//! Properties 2 to 4 hold by construction: the selected header and the heads are
//! functions of the visible files, and the high-water mark is set from the selected
//! header. They are checked so that a later change that stores these values apart
//! from the files is caught. Property 1 is the one the model can falsify.
//!
//! Run with `cargo run --release`. The exit status is 0 when every property holds
//! and 1 when at least one property has a counterexample.

use stateright::{Checker, Model, Property};
use std::fmt;

const DEV_A: usize = 0;
const DEV_B: usize = 1;
const DEVICE_NAMES: [&str; 2] = ["DevA", "DevB"];

/// Edits per device. The brief allows 2. The default run uses 1 (see the module comment).
const MAX_EDITS: u8 = 1;
/// Fork resolutions per device. Model bound, not in the brief.
const MAX_RESOLUTIONS: u8 = 1;
/// Rotation writes in total, counting restarts after an aborted commit. Model bound.
const MAX_ROTATION_WRITES: u8 = 2;
/// Highest header_revision that a commit can produce. Model bound.
const MAX_HEADER_REVISION: u8 = 2;
/// Every record is an edit, a resolution or a rotation copy, so these bounds size the array.
const MAX_RECORDS: usize =
    2 * MAX_EDITS as usize + 2 * MAX_RESOLUTIONS as usize + MAX_ROTATION_WRITES as usize;
/// The genesis header, plus one commit per base revision and device.
const MAX_HEADERS: usize = 1 + 2 * MAX_HEADER_REVISION as usize;

const PROPERTY_TEXT: [(&str, &str); 4] = [
    (
        "no_lost_edit",
        "at quiescence, every record is a current head or the parent of a record visible to both devices",
    ),
    (
        "convergence",
        "at quiescence, both devices compute the same heads and select the same header",
    ),
    (
        "no_header_rollback",
        "a high-water mark never decreases, and no device selects a header below its mark",
    ),
    (
        "no_current_use_of_future_epoch",
        "no device treats a record with key_epoch above its header epoch as a head",
    ),
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
enum RecordKind {
    #[default]
    Edit,
    Resolution,
    RotationCopy,
}

/// A record file. `parents` is a bit mask over record indices.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
struct Record {
    writer: u8,
    parents: u8,
    body: u8,
    epoch: u8,
    kind: RecordKind,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
enum HeaderKind {
    #[default]
    Genesis,
    Rotation,
    PasswordChange,
}

/// A header file. Its identity is (rev, writer).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
struct Header {
    writer: u8,
    rev: u8,
    epoch: u8,
    kind: HeaderKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Device {
    /// Bit i set: record i is visible to this device.
    seen_records: u8,
    /// Bit j set: header j is visible to this device.
    seen_headers: u8,
    /// The header_revision high-water mark (ADR 0007, High-water marks and rollback).
    hwm: u8,
    /// Set by a transition that lowers the mark. Read by no_header_rollback.
    hwm_regressed: bool,
    edits: u8,
    resolutions: u8,
    /// Bit r set: this device has already committed a header on base revision r.
    committed_from: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Rotation {
    NotStarted,
    /// Device `dev` wrote the epoch-1 copy of the head `parent`, and has not yet decided
    /// the commit.
    InFlight {
        dev: u8,
        parent: u8,
    },
    /// The last attempt aborted. A restart is pending.
    Aborted,
    Committed,
}

/// The whole model state. Fixed-size arrays and small integers keep each state
/// small, because the checker stores every state it reaches.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct State {
    records: [Record; MAX_RECORDS],
    record_count: u8,
    headers: [Header; MAX_HEADERS],
    header_count: u8,
    devices: [Device; 2],
    rotation: Rotation,
    rotation_writes: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum File {
    Record(usize),
    Header(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Action {
    /// An edit: a record whose parents are the writer's visible heads.
    Edit {
        dev: usize,
        body: u8,
        id: usize,
        parents: u8,
    },
    /// A manual fork resolution: all heads as parents, one chosen body.
    Resolve {
        dev: usize,
        body: u8,
        id: usize,
        parents: u8,
    },
    /// A resolution of heads with identical bodies, which needs no user choice.
    AutoResolve {
        dev: usize,
        body: u8,
        id: usize,
        parents: u8,
    },
    /// One file becomes visible to a device.
    Sync { dev: usize, file: File },
    /// Rotation step 3: the epoch-1 copy of the single head `parent`.
    RotateWrite {
        dev: usize,
        parent: usize,
        id: usize,
    },
    /// Rotation step 4: the re-listing passes and the epoch-1 header is committed.
    RotateCommit { dev: usize, header: usize, rev: u8 },
    /// Rotation step 4 and 5: the re-listing fails and the attempt aborts.
    RotateAbort { dev: usize },
    /// A header commit on the same epoch (password change).
    PasswordChange { dev: usize, header: usize, rev: u8 },
}

fn bit(mask: u8, i: usize) -> bool {
    (mask >> i) & 1 == 1
}

/// The mask of the first `n` bits, for n up to 8.
fn mask(n: usize) -> u8 {
    ((1u16 << n) - 1) as u8
}

fn id_list(mask: u8, prefix: &str) -> String {
    let items: Vec<String> = (0..8)
        .filter(|&i| bit(mask, i))
        .map(|i| format!("{prefix}{i}"))
        .collect();
    format!("[{}]", items.join(", "))
}

impl fmt::Display for Action {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Action::Edit {
                dev,
                body,
                id,
                parents,
            } => write!(
                f,
                "{} edits: writes r{id} with body {body}, parents {}",
                DEVICE_NAMES[dev],
                id_list(parents, "r")
            ),
            Action::Resolve {
                dev,
                body,
                id,
                parents,
            } => write!(
                f,
                "{} resolves the fork: writes r{id} with body {body}, parents {}",
                DEVICE_NAMES[dev],
                id_list(parents, "r")
            ),
            Action::AutoResolve {
                dev,
                body,
                id,
                parents,
            } => write!(
                f,
                "{} resolves identical heads automatically: writes r{id} with body {body}, parents {}",
                DEVICE_NAMES[dev],
                id_list(parents, "r")
            ),
            Action::Sync {
                dev,
                file: File::Record(i),
            } => write!(f, "{} syncs record r{i}", DEVICE_NAMES[dev]),
            Action::Sync {
                dev,
                file: File::Header(j),
            } => write!(f, "{} syncs header h{j}", DEVICE_NAMES[dev]),
            Action::RotateWrite { dev, parent, id } => write!(
                f,
                "{} starts rotation: writes epoch-1 record r{id}, copy of r{parent}",
                DEVICE_NAMES[dev]
            ),
            Action::RotateCommit { dev, header, rev } => write!(
                f,
                "{} re-lists the folder, the check passes, and commits header h{header} (rev {rev}, epoch 1)",
                DEVICE_NAMES[dev]
            ),
            Action::RotateAbort { dev } => write!(
                f,
                "{} re-lists the folder, the check fails, and the rotation attempt aborts",
                DEVICE_NAMES[dev]
            ),
            Action::PasswordChange { dev, header, rev } => write!(
                f,
                "{} commits a password change: header h{header} (rev {rev}, same epoch)",
                DEVICE_NAMES[dev]
            ),
        }
    }
}

impl State {
    fn initial() -> State {
        let genesis = Header {
            writer: DEV_A as u8,
            rev: 0,
            epoch: 0,
            kind: HeaderKind::Genesis,
        };
        let device = Device {
            seen_records: 0,
            seen_headers: 1,
            hwm: 0,
            hwm_regressed: false,
            edits: 0,
            resolutions: 0,
            committed_from: 0,
        };
        let mut headers = [Header::default(); MAX_HEADERS];
        headers[0] = genesis;
        State {
            records: [Record::default(); MAX_RECORDS],
            record_count: 0,
            headers,
            header_count: 1,
            devices: [device, device],
            rotation: Rotation::NotStarted,
            rotation_writes: 0,
        }
    }

    fn record_total(&self) -> usize {
        usize::from(self.record_count)
    }

    fn header_total(&self) -> usize {
        usize::from(self.header_count)
    }

    fn records(&self) -> &[Record] {
        &self.records[..self.record_total()]
    }

    fn headers(&self) -> &[Header] {
        &self.headers[..self.header_total()]
    }

    /// The selected header of a device: among its visible headers at or above its
    /// high-water mark, the highest revision wins and the higher writer wins a tie
    /// (task brief; ADR 0006 and ADR 0007, Header fork).
    fn selected(&self, dev: usize) -> Option<usize> {
        let device = self.devices[dev];
        let mut best: Option<usize> = None;
        for (j, h) in self.headers().iter().enumerate() {
            if !bit(device.seen_headers, j) || h.rev < device.hwm {
                continue;
            }
            best = match best {
                None => Some(j),
                Some(b) => {
                    let current = self.headers[b];
                    if (h.rev, h.writer) > (current.rev, current.writer) {
                        Some(j)
                    } else {
                        Some(b)
                    }
                }
            };
        }
        best
    }

    /// The key epoch of a device, which is the epoch of its selected header.
    fn epoch(&self, dev: usize) -> Option<u8> {
        self.selected(dev).map(|j| self.headers[j].epoch)
    }

    /// The heads of a device (ADR 0007, Heads): its visible records of its current
    /// epoch that no other visible record of that epoch lists as a parent.
    fn heads(&self, dev: usize) -> u8 {
        let Some(epoch) = self.epoch(dev) else {
            return 0;
        };
        let device = self.devices[dev];
        let mut current = 0u8;
        let mut covered = 0u8;
        for (i, r) in self.records().iter().enumerate() {
            if bit(device.seen_records, i) && r.epoch == epoch {
                current |= 1u8 << i;
                covered |= r.parents;
            }
        }
        current & !covered
    }

    /// The high-water mark moves to the revision of the selected header
    /// (ADR 0007, High-water marks and rollback). A decrease sets the regression flag.
    fn refresh_hwm(&mut self, dev: usize) {
        if let Some(j) = self.selected(dev) {
            let rev = self.headers[j].rev;
            let device = &mut self.devices[dev];
            if rev < device.hwm {
                device.hwm_regressed = true;
            }
            device.hwm = rev;
        }
    }

    /// A copy in which the device has listed the folder: every file is visible to it.
    fn listed(&self, dev: usize) -> State {
        let mut s = *self;
        s.devices[dev].seen_records = mask(s.record_total());
        s.devices[dev].seen_headers = mask(s.header_total());
        s.refresh_hwm(dev);
        s
    }

    /// The re-listing check of a rotation commit (ADR 0006 step 4, ADR 0007 open detail
    /// 19). After listing, the device must select an epoch-0 header, the only epoch-0
    /// head must still be the head the epoch-1 copy was written from, and the device
    /// must not have committed on that base revision before. Returns the base revision.
    fn rotation_commit_base(&self, dev: usize, parent: usize) -> Option<u8> {
        let after = self.listed(dev);
        let base = after.selected(dev)?;
        let header = after.headers[base];
        let passes = header.epoch == 0
            && after.heads(dev) == (1u8 << parent)
            && header.rev < MAX_HEADER_REVISION
            && (after.devices[dev].committed_from >> header.rev) & 1 == 0;
        if passes { Some(header.rev) } else { None }
    }

    /// Appends a record and makes it visible to its writer.
    fn push_record(&mut self, record: Record, id: usize) -> Option<()> {
        let slot = self.record_total();
        if slot >= MAX_RECORDS || slot != id {
            return None;
        }
        self.records[slot] = record;
        self.record_count += 1;
        self.devices[usize::from(record.writer)].seen_records |= 1u8 << slot;
        Some(())
    }

    /// Appends a header. The caller makes it visible to the writer.
    fn push_header(&mut self, header: Header, id: usize) -> Option<()> {
        let slot = self.header_total();
        if slot >= MAX_HEADERS || slot != id {
            return None;
        }
        self.headers[slot] = header;
        self.header_count += 1;
        Some(())
    }

    fn visible_to_both(&self, i: usize) -> bool {
        self.devices.iter().all(|d| bit(d.seen_records, i))
    }

    /// Quiescent: every file is visible to both devices, and no rotation attempt is
    /// in flight (see the module comment).
    fn is_quiescent(&self) -> bool {
        let all_records = mask(self.record_total());
        let all_headers = mask(self.header_total());
        matches!(self.rotation, Rotation::NotStarted | Rotation::Committed)
            && self
                .devices
                .iter()
                .all(|d| d.seen_records == all_records && d.seen_headers == all_headers)
    }

    /// Property 1: every record is a current head or the parent of a record visible
    /// to both devices. The heads are those of DevA, and convergence covers DevB.
    fn no_lost_edit(&self) -> bool {
        let heads = self.heads(DEV_A);
        (0..self.record_total()).all(|i| {
            bit(heads, i)
                || self
                    .records()
                    .iter()
                    .enumerate()
                    .any(|(k, r)| self.visible_to_both(k) && bit(r.parents, i))
        })
    }

    /// Property 2: both devices compute the same heads and select the same header.
    fn converged(&self) -> bool {
        self.heads(DEV_A) == self.heads(DEV_B) && self.selected(DEV_A) == self.selected(DEV_B)
    }

    /// Property 3: no mark decreases, and every selected header is at or above the mark.
    fn no_header_rollback(&self) -> bool {
        self.devices.iter().enumerate().all(|(dev, d)| {
            !d.hwm_regressed
                && match self.selected(dev) {
                    Some(j) => self.headers[j].rev >= d.hwm,
                    None => false,
                }
        })
    }

    /// Property 4: no head has a key_epoch above the device's header epoch.
    fn no_future_epoch_head(&self) -> bool {
        (0..2).all(|dev| {
            let heads = self.heads(dev);
            match self.epoch(dev) {
                Some(epoch) => (0..self.record_total())
                    .all(|i| !bit(heads, i) || self.records[i].epoch <= epoch),
                None => heads == 0,
            }
        })
    }
}

struct Protocol;

impl Model for Protocol {
    type State = State;
    type Action = Action;

    fn init_states(&self) -> Vec<State> {
        vec![State::initial()]
    }

    fn actions(&self, s: &State, out: &mut Vec<Action>) {
        let records = s.record_total();
        let room = records < MAX_RECORDS;
        for dev in [DEV_A, DEV_B] {
            let device = s.devices[dev];
            let heads = s.heads(dev);
            let head_ids: Vec<usize> = (0..records).filter(|&i| bit(heads, i)).collect();

            if device.edits < MAX_EDITS && room && s.epoch(dev).is_some() {
                for body in 0..2u8 {
                    out.push(Action::Edit {
                        dev,
                        body,
                        id: records,
                        parents: heads,
                    });
                }
            }

            if head_ids.len() >= 2 && device.resolutions < MAX_RESOLUTIONS && room {
                let first = s.records[head_ids[0]].body;
                if head_ids.iter().all(|&i| s.records[i].body == first) {
                    out.push(Action::AutoResolve {
                        dev,
                        body: first,
                        id: records,
                        parents: heads,
                    });
                } else {
                    for body in 0..2u8 {
                        out.push(Action::Resolve {
                            dev,
                            body,
                            id: records,
                            parents: heads,
                        });
                    }
                }
            }

            for i in 0..records {
                if !bit(device.seen_records, i) {
                    out.push(Action::Sync {
                        dev,
                        file: File::Record(i),
                    });
                }
            }
            for j in 0..s.header_total() {
                if !bit(device.seen_headers, j) {
                    out.push(Action::Sync {
                        dev,
                        file: File::Header(j),
                    });
                }
            }

            if matches!(s.rotation, Rotation::NotStarted | Rotation::Aborted)
                && s.rotation_writes < MAX_ROTATION_WRITES
                && room
                && s.epoch(dev) == Some(0)
                && head_ids.len() == 1
            {
                out.push(Action::RotateWrite {
                    dev,
                    parent: head_ids[0],
                    id: records,
                });
            }

            if let Rotation::InFlight {
                dev: writer,
                parent,
            } = s.rotation
                && usize::from(writer) == dev
            {
                let parent = usize::from(parent);
                match s.rotation_commit_base(dev, parent) {
                    Some(base_rev) => out.push(Action::RotateCommit {
                        dev,
                        header: s.header_total(),
                        rev: base_rev + 1,
                    }),
                    None => out.push(Action::RotateAbort { dev }),
                }
            }

            if let Some(base) = s.selected(dev) {
                let header = s.headers[base];
                if header.rev < MAX_HEADER_REVISION
                    && (device.committed_from >> header.rev) & 1 == 0
                    && s.header_total() < MAX_HEADERS
                {
                    out.push(Action::PasswordChange {
                        dev,
                        header: s.header_total(),
                        rev: header.rev + 1,
                    });
                }
            }
        }
    }

    fn next_state(&self, last: &State, action: Action) -> Option<State> {
        let mut s = *last;
        match action {
            Action::Edit {
                dev,
                body,
                id,
                parents,
            } => {
                let epoch = s.epoch(dev)?;
                s.push_record(
                    Record {
                        writer: dev as u8,
                        parents,
                        body,
                        epoch,
                        kind: RecordKind::Edit,
                    },
                    id,
                )?;
                s.devices[dev].edits += 1;
            }
            Action::Resolve {
                dev,
                body,
                id,
                parents,
            }
            | Action::AutoResolve {
                dev,
                body,
                id,
                parents,
            } => {
                let epoch = s.epoch(dev)?;
                s.push_record(
                    Record {
                        writer: dev as u8,
                        parents,
                        body,
                        epoch,
                        kind: RecordKind::Resolution,
                    },
                    id,
                )?;
                s.devices[dev].resolutions += 1;
            }
            Action::Sync { dev, file } => {
                match file {
                    File::Record(i) => s.devices[dev].seen_records |= 1u8 << i,
                    File::Header(j) => s.devices[dev].seen_headers |= 1u8 << j,
                }
                s.refresh_hwm(dev);
            }
            Action::RotateWrite { dev, parent, id } => {
                let body = s.records[parent].body;
                s.push_record(
                    Record {
                        writer: dev as u8,
                        parents: 1u8 << parent,
                        body,
                        epoch: 1,
                        kind: RecordKind::RotationCopy,
                    },
                    id,
                )?;
                s.rotation_writes += 1;
                s.rotation = Rotation::InFlight {
                    dev: dev as u8,
                    parent: parent as u8,
                };
            }
            Action::RotateCommit { dev, header, rev } => {
                let Rotation::InFlight {
                    dev: writer,
                    parent,
                } = s.rotation
                else {
                    return None;
                };
                if usize::from(writer) != dev {
                    return None;
                }
                let base_rev = s.rotation_commit_base(dev, usize::from(parent))?;
                if base_rev + 1 != rev {
                    return None;
                }
                s = s.listed(dev);
                s.push_header(
                    Header {
                        writer: dev as u8,
                        rev,
                        epoch: 1,
                        kind: HeaderKind::Rotation,
                    },
                    header,
                )?;
                s.devices[dev].seen_headers |= 1u8 << header;
                s.devices[dev].committed_from |= 1u8 << base_rev;
                s.refresh_hwm(dev);
                s.rotation = Rotation::Committed;
            }
            Action::RotateAbort { dev } => {
                let Rotation::InFlight {
                    dev: writer,
                    parent,
                } = s.rotation
                else {
                    return None;
                };
                if usize::from(writer) != dev
                    || s.rotation_commit_base(dev, usize::from(parent)).is_some()
                {
                    return None;
                }
                s = s.listed(dev);
                s.rotation = Rotation::Aborted;
            }
            Action::PasswordChange { dev, header, rev } => {
                let base = s.selected(dev)?;
                let base_header = s.headers[base];
                if rev != base_header.rev + 1 {
                    return None;
                }
                s.push_header(
                    Header {
                        writer: dev as u8,
                        rev,
                        epoch: base_header.epoch,
                        kind: HeaderKind::PasswordChange,
                    },
                    header,
                )?;
                s.devices[dev].seen_headers |= 1u8 << header;
                s.devices[dev].committed_from |= 1u8 << base_header.rev;
                s.refresh_hwm(dev);
            }
        }
        Some(s)
    }

    fn properties(&self) -> Vec<Property<Self>> {
        vec![
            Property::always("no_lost_edit", |_: &Protocol, s: &State| {
                !s.is_quiescent() || s.no_lost_edit()
            }),
            Property::always("convergence", |_: &Protocol, s: &State| {
                !s.is_quiescent() || s.converged()
            }),
            Property::always("no_header_rollback", |_: &Protocol, s: &State| {
                s.no_header_rollback()
            }),
            Property::always(
                "no_current_use_of_future_epoch",
                |_: &Protocol, s: &State| s.no_future_epoch_head(),
            ),
        ]
    }
}

fn print_state(s: &State, indent: &str) {
    for (i, r) in s.records().iter().enumerate() {
        println!(
            "{indent}r{i}: writer {}, epoch {}, body {}, parents {}, {:?}, seen by DevA: {}, DevB: {}",
            DEVICE_NAMES[usize::from(r.writer)],
            r.epoch,
            r.body,
            id_list(r.parents, "r"),
            r.kind,
            bit(s.devices[DEV_A].seen_records, i),
            bit(s.devices[DEV_B].seen_records, i),
        );
    }
    for (j, h) in s.headers().iter().enumerate() {
        println!(
            "{indent}h{j}: writer {}, rev {}, epoch {}, {:?}, seen by DevA: {}, DevB: {}",
            DEVICE_NAMES[usize::from(h.writer)],
            h.rev,
            h.epoch,
            h.kind,
            bit(s.devices[DEV_A].seen_headers, j),
            bit(s.devices[DEV_B].seen_headers, j),
        );
    }
    for dev in [DEV_A, DEV_B] {
        let selected = s
            .selected(dev)
            .map_or_else(|| "none".to_string(), |j| format!("h{j}"));
        println!(
            "{indent}{}: selects {selected}, epoch {:?}, hwm {}, heads {}",
            DEVICE_NAMES[dev],
            s.epoch(dev),
            s.devices[dev].hwm,
            id_list(s.heads(dev), "r"),
        );
    }
    println!(
        "{indent}rotation: {:?}, rotation writes {}",
        s.rotation, s.rotation_writes
    );
}

/// Runs the checker with the depth bound `actions + 2`. The bound checks every state with
/// at most `actions` actions, because a state with `k` actions has depth `k + 1` and a job
/// at the bound is skipped before its properties are checked. Returns a counterexample
/// of `name` within that bound, if there is one.
fn counterexample_within(name: &'static str, actions: usize) -> Option<(Vec<Action>, State)> {
    let checker = Protocol
        .checker()
        .target_max_depth(actions + 2)
        .spawn_bfs()
        .join();
    checker.discovery(name).map(|path| {
        let last = *path.last_state();
        (path.into_actions(), last)
    })
}

/// Stateright's BFS keeps the last violation that it visits, not the first, so its
/// counterexample is not necessarily the shortest. The shortest counterexample is found
/// by binary search on the bound: a counterexample within `n` actions exists for every
/// `n` from the shortest length upwards, so the search finds the smallest such `n`.
fn shortest_counterexample(name: &'static str, longest: usize) -> Option<(Vec<Action>, State)> {
    let (mut low, mut high) = (0, longest);
    while low < high {
        let middle = (low + high) / 2;
        if counterexample_within(name, middle).is_some() {
            high = middle;
        } else {
            low = middle + 1;
        }
    }
    counterexample_within(name, high)
}

fn main() {
    let checker = Protocol.checker().spawn_bfs().join();
    println!("Folder-backend sync protocol model, Stateright 0.31.0, breadth-first search");
    println!("Distinct states explored: {}", checker.unique_state_count());
    println!("States generated, with repeats: {}", checker.state_count());
    println!();

    let mut all_hold = true;
    for property in Protocol.properties() {
        let text = PROPERTY_TEXT
            .iter()
            .find(|(name, _)| *name == property.name)
            .map_or("", |(_, text)| *text);
        match checker.discovery(property.name) {
            None => println!("{}: holds. {}", property.name, text),
            Some(path) => {
                all_hold = false;
                let unbounded_steps = path.into_actions().len();
                println!("{}: FAILS. {}", property.name, text);
                match shortest_counterexample(property.name, unbounded_steps) {
                    Some((actions, last)) => {
                        println!(
                            "  Shortest counterexample, {} steps (the unbounded run reported {} steps):",
                            actions.len(),
                            unbounded_steps
                        );
                        for (k, action) in actions.iter().enumerate() {
                            println!("  {:>2}. {}", k + 1, action);
                        }
                        println!("  State at the end of the counterexample:");
                        print_state(&last, "    ");
                    }
                    None => {
                        println!("  Internal error: the bounded search found no counterexample.")
                    }
                }
            }
        }
        println!();
    }

    if all_hold {
        println!("Exit status 0: every property holds.");
        std::process::exit(0);
    } else {
        println!("Exit status 1: at least one property has a counterexample.");
        std::process::exit(1);
    }
}
