//! Exhaustive check of the folder-backend sync protocol.
//!
//! The model follows ADR 0005 (header identity and key epochs), ADR 0006 (rotation,
//! header fork and the epoch rules) and ADR 0007 (records, heads, forks, the
//! high-water marks and the header tie-break). It is a finite model:
//!
//! * two devices, DevA and DevB, with writer identifiers A < B;
//! * one item, with at most MAX_EDITS edits per device. The brief allows two. The
//!   default run uses one (see the report of the run in ADR 0007, open details 32
//!   to 34);
//! * a folder backend: a file reaches the other device only through a sync step of
//!   that device, in any order and after any delay;
//! * at most one rotation (epoch 0 to epoch 1) in total. A rotation attempt writes the
//!   epoch-1 copy of the item's single head, then commits a header at epoch 1, or
//!   aborts. At most MAX_ROTATION_WRITES attempts;
//! * header commits on the same epoch (password changes), at most once per base
//!   revision per device. Two such commits on one base give two header files with
//!   the same header_revision, which is the header fork of ADR 0006.
//!
//! Rules of ADR 0007 open details 32 to 34, as the model implements them:
//!
//! * R1 (open detail 32), action `Reencrypt`. A device whose selected header has a
//!   higher key epoch than one of its own records re-encrypts each such record that is
//!   still a head of its epoch. The new record has the old record as its only parent,
//!   the new epoch and the new device's selected attempt id. Its id is derived from the
//!   old record and the new epoch, so a second write of the same re-encryption is
//!   identical and adds no record. Re-encryption applies to own records only, as the
//!   rule says, so two devices never write the same re-encryption in this model. D-MANDATORY
//!   (open detail 36) makes the step required, so a state in which it is pending is not
//!   quiescent (see the quiescence rule below).
//! * R2 (open detail 33). The highest key epoch among the headers a device has seen is
//!   a floor, and a header below the floor is never selected. The selection itself is
//!   the header rules below, which replace the comparison of revisions across epochs.
//! * Header rules of ADR 0007 open detail 35 (decided), as the model implements them:
//!   * D-ORDER. A header is ordered by (key epoch, header_revision, writer identifier).
//!   * D-SELECT. Among the headers a device has verified, it selects the highest epoch;
//!     within that epoch the highest header_revision; within equal revisions the highest
//!     writer identifier.
//!   * D-MARK. The high-water mark of header_revision is kept per key epoch. A candidate's
//!     revision is compared only with the mark of its own epoch. A mark never decreases.
//!   * D-SUPERSEDED. A visible header below the highest epoch the device has seen is put
//!     in the device's archive set. It is never selected. The notice to the user is not
//!     modelled.
//!   * D-COMMIT. A device commits a header only at its own current epoch. A commit at an
//!     epoch below the highest epoch it has seen is not an available action.
//! * R3 (open detail 34). Each rotation attempt draws an attempt id before its record is
//!   written. The record and the committed header carry it. A password change keeps the
//!   attempt id of the header it changes, so it stays in the same rotation. Heads count
//!   only the records of the selected header's epoch and attempt id. A record of an
//!   aborted attempt is not a head, and no record names it as a parent.
//!
//! Bounds that the brief does not state, added so that the state space is finite:
//! at most one fork resolution per device, at most two rotation attempts in total (the
//! second one is a restart after an aborted commit), and header revisions up to
//! MAX_HEADER_REVISION. These cut behaviour. The array sizes are derived from the
//! bounds, so the record and header arrays can never fill up.
//!
//! Modelling choices where the ADRs leave the point open:
//!
//! * Quiescence is "every file visible to both devices, no rotation attempt in flight,
//!   and no device with a pending mandatory re-encryption". An attempt in flight has a
//!   pending re-listing (ADR 0006 step 4), which is pending sync. Without this rule, a
//!   rotation that wrote its record and stopped would be a quiescent state with an
//!   orphan, a two-step counterexample. A pending mandatory re-encryption (D-MANDATORY,
//!   ADR 0007 open detail 36) is work that the device must still do, so the safety
//!   properties are not checked in a state in which it is pending.
//! * The rotation commit re-lists the folder. If the epoch-0 heads have moved from
//!   the single head the epoch-1 copy was written from, the attempt aborts (ADR 0006
//!   step 4 and ADR 0007 open detail 19). The epoch-1 copy stays as an orphan
//!   (ADR 0006, Orphans) and the attempt restarts later.
//! * The attempt id is a fresh value per attempt. With 128-bit random identifiers a
//!   collision is negligible, so the model uses distinct values. Epoch-0 records and the
//!   genesis header carry attempt id 0, which no rotation draws.
//! * The password-based candidate test of ADR 0007 (Header fork, steps 1 to 4), the write
//!   refusal during a fork (step 1), the header MAC checks and the local unlock cache are
//!   not modelled. A visible header counts as verified, which is the model's reading of
//!   "the password slot unwraps and the header MAC verifies" in D-SELECT.
//! * A record of an earlier epoch is not used for heads. It is superseded history, and
//!   R1 re-encrypts the own records of that kind that are still heads. A record of a
//!   later epoch is pending.
//! * Masks are u16, so that records and headers can each number up to 16.
//!
//! The selected header and the heads are functions of the visible files, and the
//! high-water marks are set from the selected header. Property 4 holds for that reason.
//! Properties 2 and 3 are checked so that a later change that stores these values apart
//! from the files is caught. With one mark for all epochs, a device could select no
//! header (open detail 33, as the run before D-MARK showed). With one mark per epoch (D-MARK)
//! a mark is set only from a selected header, which stays visible, so the floor epoch
//! always has a candidate. Property 3 still counts a device that selects no header as
//! failing, and property 2 still fails when one device selects a header and the other
//! does not.
//!
//! Run with `cargo run --release`. The exit status is 0 when every property holds
//! and 1 when at least one property has a counterexample.

use stateright::{Checker, Model, Property};
use std::fmt;

const DEV_A: usize = 0;
const DEV_B: usize = 1;
const DEVICE_NAMES: [&str; 2] = ["DevA", "DevB"];

/// A set of record or header indices, one bit per index.
type Mask = u16;

/// Edits per device. The brief allows 2. The default run uses 1 (see the module comment).
/// The bounds of the run are printed at the top of its output.
const MAX_EDITS: u8 = 1;
/// Fork resolutions per device. Model bound, not in the brief.
const MAX_RESOLUTIONS: u8 = 1;
/// Rotation attempts in total, each writing one record. Model bound: a restart after
/// an aborted commit is the second attempt.
const MAX_ROTATION_WRITES: u8 = 2;
/// Highest header_revision that a commit can produce. Model bound.
const MAX_HEADER_REVISION: u8 = 2;
/// The edits and the resolutions of both devices. Each one is a base record.
const BASE_RECORDS: usize = 2 * MAX_EDITS as usize + 2 * MAX_RESOLUTIONS as usize;
/// Every record is a base record, a re-encryption of a base record (R1 writes each base
/// record at most once, because the id is derived from the record and the epoch), or a
/// rotation copy.
const MAX_RECORDS: usize = 2 * BASE_RECORDS + MAX_ROTATION_WRITES as usize;
/// The genesis header, plus one commit per base revision and device.
const MAX_HEADERS: usize = 1 + 2 * MAX_HEADER_REVISION as usize;
/// Key epochs of the model: 0 (the genesis header) and 1 (the one rotation). Each device
/// keeps one header_revision high-water mark per epoch (D-MARK).
const EPOCHS: usize = 2;

const _: () = assert!(MAX_RECORDS <= Mask::BITS as usize);
const _: () = assert!(MAX_HEADERS <= Mask::BITS as usize);

const PROPERTY_TEXT: [(&str, &str); 4] = [
    (
        "no_lost_edit",
        "at quiescence, every record other than a rotation copy is a current head or the parent of a record visible to both devices",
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
    /// R1: an own record of an earlier epoch, written again under the new epoch.
    Reencryption,
}

/// A record file. `parents` is a mask over record indices.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
struct Record {
    writer: u8,
    parents: Mask,
    body: u8,
    epoch: u8,
    /// The attempt id (R3). Epoch-0 records carry 0, and a rotation copy carries the
    /// id of its attempt. Other records carry the attempt id of their selected header.
    attempt: u8,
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
    /// The attempt id (R3). A rotation header carries the id of its attempt. A password
    /// change carries the id of the header it changes.
    attempt: u8,
    kind: HeaderKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Device {
    /// Bit i set: record i is visible to this device.
    seen_records: Mask,
    /// Bit j set: header j is visible to this device.
    seen_headers: Mask,
    /// Bit j set: this device has archived header j as superseded (D-SUPERSEDED).
    archived: Mask,
    /// The header_revision high-water mark of each key epoch (ADR 0007, High-water marks and
    /// rollback, as refined by D-MARK).
    hwm: [u8; EPOCHS],
    /// Set by a transition that lowers a mark. Read by no_header_rollback.
    hwm_regressed: bool,
    edits: u8,
    resolutions: u8,
    /// Bit r set: this device has already committed a header on base revision r.
    committed_from: Mask,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Rotation {
    NotStarted,
    /// Device `dev` wrote the epoch-1 copy of the head `parent` under attempt `attempt`,
    /// and has not yet decided the commit.
    InFlight {
        dev: u8,
        parent: u8,
        attempt: u8,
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
        parents: Mask,
    },
    /// A manual fork resolution: all heads as parents, one chosen body.
    Resolve {
        dev: usize,
        body: u8,
        id: usize,
        parents: Mask,
    },
    /// A resolution of heads with identical bodies, which needs no user choice.
    AutoResolve {
        dev: usize,
        body: u8,
        id: usize,
        parents: Mask,
    },
    /// R1: device `dev` re-encrypts its own record `source` under its selected header.
    /// `id` is the derived id. If a record with that id exists, the write is identical.
    Reencrypt {
        dev: usize,
        source: usize,
        id: usize,
    },
    /// One file becomes visible to a device.
    Sync { dev: usize, file: File },
    /// Rotation step 3: the epoch-1 copy of the single head `parent`, under a new attempt.
    RotateWrite {
        dev: usize,
        parent: usize,
        id: usize,
        attempt: u8,
    },
    /// Rotation step 4: the re-listing passes and the epoch-1 header is committed.
    RotateCommit {
        dev: usize,
        header: usize,
        rev: u8,
        attempt: u8,
    },
    /// Rotation step 4 and 5: the re-listing fails and the attempt aborts.
    RotateAbort { dev: usize },
    /// A header commit on the same epoch (password change).
    PasswordChange { dev: usize, header: usize, rev: u8 },
}

fn bit(mask: Mask, i: usize) -> bool {
    (mask >> i) & 1 == 1
}

/// D-ORDER: a header is ordered by (key_epoch, header_revision, writer identifier), compared
/// in that order. The writer identifiers of the model are the device indices, with DevA < DevB.
fn order_key(h: &Header) -> (u8, u8, u8) {
    (h.epoch, h.rev, h.writer)
}

/// The mask of the first `n` bits.
fn mask(n: usize) -> Mask {
    ((1u32 << n) - 1) as Mask
}

fn id_list(mask: Mask, prefix: &str) -> String {
    let items: Vec<String> = (0..16)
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
            Action::Reencrypt { dev, source, id } => write!(
                f,
                "{} re-encrypts its own record r{source} under the new epoch: writes r{id}, parent r{source}",
                DEVICE_NAMES[dev]
            ),
            Action::Sync {
                dev,
                file: File::Record(i),
            } => write!(f, "{} syncs record r{i}", DEVICE_NAMES[dev]),
            Action::Sync {
                dev,
                file: File::Header(j),
            } => write!(f, "{} syncs header h{j}", DEVICE_NAMES[dev]),
            Action::RotateWrite {
                dev,
                parent,
                id,
                attempt,
            } => write!(
                f,
                "{} starts rotation attempt {attempt}: writes epoch-1 record r{id}, copy of r{parent}",
                DEVICE_NAMES[dev]
            ),
            Action::RotateCommit {
                dev,
                header,
                rev,
                attempt,
            } => write!(
                f,
                "{} re-lists the folder, the check passes, and commits header h{header} (rev {rev}, epoch 1, attempt {attempt})",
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
            attempt: 0,
            kind: HeaderKind::Genesis,
        };
        let device = Device {
            seen_records: 0,
            seen_headers: 1,
            archived: 0,
            hwm: [0; EPOCHS],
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

    /// The selected header of a device (ADR 0007, open detail 35: D-SELECT and D-MARK).
    ///
    /// A visible header is a candidate unless this device has archived it as superseded
    /// (D-SUPERSEDED), or its revision is below the high-water mark of its own epoch (D-MARK).
    /// The winner is the candidate with the highest (key_epoch, header_revision, writer
    /// identifier) (D-ORDER, D-SELECT). Superseded headers are archived, so the winner is
    /// always at the highest epoch the device has seen (R2).
    fn selected(&self, dev: usize) -> Option<usize> {
        let device = self.devices[dev];
        let mut best: Option<usize> = None;
        for (j, h) in self.headers().iter().enumerate() {
            if !bit(device.seen_headers, j)
                || bit(device.archived, j)
                || h.rev < device.hwm[usize::from(h.epoch)]
            {
                continue;
            }
            best = match best {
                None => Some(j),
                Some(b) if order_key(h) > order_key(&self.headers[b]) => Some(j),
                Some(b) => Some(b),
            };
        }
        best
    }

    /// The highest key epoch among the headers this device has seen (D-SUPERSEDED, D-COMMIT).
    fn highest_epoch_seen(&self, dev: usize) -> u8 {
        self.headers()
            .iter()
            .enumerate()
            .filter(|&(j, _)| bit(self.devices[dev].seen_headers, j))
            .map(|(_, h)| h.epoch)
            .max()
            .unwrap_or(0)
    }

    /// D-COMMIT: a commit is allowed only at an epoch that is not below the highest epoch the
    /// device has seen. A password change passes the device's own current epoch, which is the
    /// epoch of its selected header. A rotation passes epoch 1, the epoch it creates.
    fn commit_allowed(&self, dev: usize, epoch: u8) -> bool {
        epoch >= self.highest_epoch_seen(dev)
    }

    /// The key epoch of a device, which is the epoch of its selected header.
    fn epoch(&self, dev: usize) -> Option<u8> {
        self.selected(dev).map(|j| self.headers[j].epoch)
    }

    /// The epoch and the attempt id of the selected header of a device (R3).
    fn group(&self, dev: usize) -> Option<(u8, u8)> {
        self.selected(dev)
            .map(|j| (self.headers[j].epoch, self.headers[j].attempt))
    }

    /// The heads of a device (ADR 0007, Heads, with R3): its visible records whose epoch and
    /// attempt id equal those of its selected header, and that no other such record lists as
    /// a parent.
    fn heads(&self, dev: usize) -> Mask {
        let Some((epoch, attempt)) = self.group(dev) else {
            return 0;
        };
        let device = self.devices[dev];
        let mut current: Mask = 0;
        let mut covered: Mask = 0;
        for (i, r) in self.records().iter().enumerate() {
            if bit(device.seen_records, i) && r.epoch == epoch && r.attempt == attempt {
                current |= 1u16 << i;
                covered |= r.parents;
            }
        }
        current & !covered
    }

    /// R1 source test (open detail 32): record `i` is still a head of its own epoch and
    /// attempt, as `dev` sees it. No visible record of that epoch and attempt names it as a
    /// parent. A record that no visible record names as a parent passes this test too, so the
    /// test covers both readings of "still a head or unreferenced".
    fn is_head_of_its_group(&self, dev: usize, i: usize) -> bool {
        let device = self.devices[dev];
        let r = self.records[i];
        !self.records().iter().enumerate().any(|(k, s)| {
            bit(device.seen_records, k)
                && s.epoch == r.epoch
                && s.attempt == r.attempt
                && bit(s.parents, i)
        })
    }

    /// The re-encryption of record `source` under `epoch`, if the records hold it (R1). The
    /// id is derived from the source and the epoch, so at most one such record exists.
    fn reencryption_of(&self, source: usize, epoch: u8) -> Option<usize> {
        self.records().iter().position(|r| {
            r.kind == RecordKind::Reencryption && r.parents == 1u16 << source && r.epoch == epoch
        })
    }

    /// The record that device `dev` writes to re-encrypt its own record `source` under its
    /// selected header (R1). Its body is the body of `source`, and its parent is `source`.
    fn reencrypt_record(&self, dev: usize, source: usize) -> Option<Record> {
        let (epoch, attempt) = self.group(dev)?;
        Some(Record {
            writer: dev as u8,
            parents: 1u16 << source,
            body: self.records[source].body,
            epoch,
            attempt,
            kind: RecordKind::Reencryption,
        })
    }

    /// D-MANDATORY (ADR 0007, open detail 36): `dev` has a pending mandatory re-encryption when
    /// one of its own visible records has an epoch below the epoch of its selected header, is
    /// still a head or unreferenced in its own group (the R1 source test), and has no
    /// re-encryption under the selected epoch yet. These are the conditions under which the
    /// Reencrypt action offers that record. The derived id makes a second write identical, so
    /// the existence of the re-encryption in the store is enough to count it as done.
    fn has_pending_reencryption(&self, dev: usize) -> bool {
        let Some(epoch) = self.epoch(dev) else {
            return false;
        };
        let device = self.devices[dev];
        (0..self.record_total()).any(|i| {
            let r = self.records[i];
            usize::from(r.writer) == dev
                && bit(device.seen_records, i)
                && r.epoch < epoch
                && self.is_head_of_its_group(dev, i)
                && self.reencryption_of(i, epoch).is_none()
        })
    }

    /// D-SUPERSEDED: archives every visible header below the highest epoch the device has
    /// seen, then moves the marks (see refresh_hwm).
    fn refresh_view(&mut self, dev: usize) {
        let highest = self.highest_epoch_seen(dev);
        let superseded: Mask = self
            .headers()
            .iter()
            .enumerate()
            .filter(|&(j, h)| bit(self.devices[dev].seen_headers, j) && h.epoch < highest)
            .fold(0, |acc, (j, _)| acc | (1u16 << j));
        self.devices[dev].archived |= superseded;
        self.refresh_hwm(dev);
    }

    /// The high-water mark of the selected header's epoch moves to its revision (ADR 0007,
    /// High-water marks and rollback; D-MARK). A mark never decreases. A selection that would
    /// lower a mark sets the regression flag, which no_header_rollback reads.
    fn refresh_hwm(&mut self, dev: usize) {
        if let Some(j) = self.selected(dev) {
            let header = self.headers[j];
            let device = &mut self.devices[dev];
            let epoch = usize::from(header.epoch);
            if header.rev < device.hwm[epoch] {
                device.hwm_regressed = true;
            }
            device.hwm[epoch] = device.hwm[epoch].max(header.rev);
        }
    }

    /// A copy in which the device has listed the folder: every file is visible to it.
    fn listed(&self, dev: usize) -> State {
        let mut s = *self;
        s.devices[dev].seen_records = mask(s.record_total());
        s.devices[dev].seen_headers = mask(s.header_total());
        s.refresh_view(dev);
        s
    }

    /// The re-listing check of a rotation commit (ADR 0006 step 4, ADR 0007 open detail
    /// 19). After listing, the device must select an epoch-0 header, the only epoch-0
    /// head must still be the head the epoch-1 copy was written from, the device
    /// must not have committed on that base revision before, and the commit at epoch 1
    /// must be allowed (D-COMMIT). Returns the base revision.
    fn rotation_commit_base(&self, dev: usize, parent: usize) -> Option<u8> {
        let after = self.listed(dev);
        let base = after.selected(dev)?;
        let header = after.headers[base];
        let passes = header.epoch == 0
            && after.heads(dev) == (1u16 << parent)
            && header.rev < MAX_HEADER_REVISION
            && (after.devices[dev].committed_from >> header.rev) & 1 == 0
            && after.commit_allowed(dev, 1);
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
        self.devices[usize::from(record.writer)].seen_records |= 1u16 << slot;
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

    /// Quiescent: every file is visible to both devices, no rotation attempt is in flight,
    /// and no device has a pending mandatory re-encryption (see the module comment).
    fn is_quiescent(&self) -> bool {
        let all_records = mask(self.record_total());
        let all_headers = mask(self.header_total());
        matches!(self.rotation, Rotation::NotStarted | Rotation::Committed)
            && [DEV_A, DEV_B]
                .iter()
                .all(|&dev| !self.has_pending_reencryption(dev))
            && self
                .devices
                .iter()
                .all(|d| d.seen_records == all_records && d.seen_headers == all_headers)
    }

    /// Property 1 (ADR 0007, open detail 37, D-SCOPE): every record other than a rotation copy
    /// is a current head or the parent of a record visible to both devices. A rotation copy is
    /// exempt, because the record it copies stays in the history as a parent. The heads are
    /// those of DevA, and convergence covers DevB.
    fn no_lost_edit(&self) -> bool {
        let heads = self.heads(DEV_A);
        (0..self.record_total()).all(|i| {
            self.records[i].kind == RecordKind::RotationCopy
                || bit(heads, i)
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
                    Some(j) => self.headers[j].rev >= d.hwm[usize::from(self.headers[j].epoch)],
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

            // R1: once the device selects a header of a higher epoch, it re-encrypts each of
            // its own records of an earlier epoch that are still heads of that epoch.
            if let Some(epoch) = s.epoch(dev) {
                for i in 0..records {
                    let r = s.records[i];
                    if usize::from(r.writer) != dev
                        || !bit(device.seen_records, i)
                        || r.epoch >= epoch
                        || !s.is_head_of_its_group(dev, i)
                    {
                        continue;
                    }
                    let id = match s.reencryption_of(i, epoch) {
                        Some(existing) => existing,
                        None if room => records,
                        None => continue,
                    };
                    out.push(Action::Reencrypt { dev, source: i, id });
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
                    attempt: s.rotation_writes + 1,
                });
            }

            if let Rotation::InFlight {
                dev: writer,
                parent,
                attempt,
            } = s.rotation
                && usize::from(writer) == dev
            {
                let parent = usize::from(parent);
                match s.rotation_commit_base(dev, parent) {
                    Some(base_rev) => out.push(Action::RotateCommit {
                        dev,
                        header: s.header_total(),
                        rev: base_rev + 1,
                        attempt,
                    }),
                    None => out.push(Action::RotateAbort { dev }),
                }
            }

            if let Some(base) = s.selected(dev) {
                let header = s.headers[base];
                if header.rev < MAX_HEADER_REVISION
                    && (device.committed_from >> header.rev) & 1 == 0
                    && s.header_total() < MAX_HEADERS
                    && s.commit_allowed(dev, header.epoch)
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
                let (epoch, attempt) = s.group(dev)?;
                s.push_record(
                    Record {
                        writer: dev as u8,
                        parents,
                        body,
                        epoch,
                        attempt,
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
                let (epoch, attempt) = s.group(dev)?;
                s.push_record(
                    Record {
                        writer: dev as u8,
                        parents,
                        body,
                        epoch,
                        attempt,
                        kind: RecordKind::Resolution,
                    },
                    id,
                )?;
                s.devices[dev].resolutions += 1;
            }
            Action::Reencrypt { dev, source, id } => {
                let record = s.reencrypt_record(dev, source)?;
                if id < s.record_total() {
                    // The record with the derived id exists. The write is identical, so it
                    // changes nothing but the writer's view of it.
                    if s.records[id] != record {
                        return None;
                    }
                    s.devices[dev].seen_records |= 1u16 << id;
                } else {
                    s.push_record(record, id)?;
                }
            }
            Action::Sync { dev, file } => {
                match file {
                    File::Record(i) => s.devices[dev].seen_records |= 1u16 << i,
                    File::Header(j) => s.devices[dev].seen_headers |= 1u16 << j,
                }
                s.refresh_view(dev);
            }
            Action::RotateWrite {
                dev,
                parent,
                id,
                attempt,
            } => {
                // R3: the attempt id is drawn before the first record is written.
                if attempt != s.rotation_writes + 1 {
                    return None;
                }
                let body = s.records[parent].body;
                s.push_record(
                    Record {
                        writer: dev as u8,
                        parents: 1u16 << parent,
                        body,
                        epoch: 1,
                        attempt,
                        kind: RecordKind::RotationCopy,
                    },
                    id,
                )?;
                s.rotation_writes += 1;
                s.rotation = Rotation::InFlight {
                    dev: dev as u8,
                    parent: parent as u8,
                    attempt,
                };
            }
            Action::RotateCommit {
                dev,
                header,
                rev,
                attempt,
            } => {
                let Rotation::InFlight {
                    dev: writer,
                    parent,
                    attempt: in_flight,
                } = s.rotation
                else {
                    return None;
                };
                if usize::from(writer) != dev || in_flight != attempt {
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
                        attempt,
                        kind: HeaderKind::Rotation,
                    },
                    header,
                )?;
                s.devices[dev].seen_headers |= 1u16 << header;
                s.devices[dev].committed_from |= 1u16 << base_rev;
                s.refresh_view(dev);
                s.rotation = Rotation::Committed;
            }
            Action::RotateAbort { dev } => {
                let Rotation::InFlight {
                    dev: writer,
                    parent,
                    ..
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
                if rev != base_header.rev + 1 || !s.commit_allowed(dev, base_header.epoch) {
                    return None;
                }
                s.push_header(
                    Header {
                        writer: dev as u8,
                        rev,
                        epoch: base_header.epoch,
                        attempt: base_header.attempt,
                        kind: HeaderKind::PasswordChange,
                    },
                    header,
                )?;
                s.devices[dev].seen_headers |= 1u16 << header;
                s.devices[dev].committed_from |= 1u16 << base_header.rev;
                s.refresh_view(dev);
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
            "{indent}r{i}: writer {}, epoch {}, attempt {}, body {}, parents {}, {:?}, seen by DevA: {}, DevB: {}",
            DEVICE_NAMES[usize::from(r.writer)],
            r.epoch,
            r.attempt,
            r.body,
            id_list(r.parents, "r"),
            r.kind,
            bit(s.devices[DEV_A].seen_records, i),
            bit(s.devices[DEV_B].seen_records, i),
        );
    }
    for (j, h) in s.headers().iter().enumerate() {
        println!(
            "{indent}h{j}: writer {}, rev {}, epoch {}, attempt {}, {:?}, seen by DevA: {}, DevB: {}",
            DEVICE_NAMES[usize::from(h.writer)],
            h.rev,
            h.epoch,
            h.attempt,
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
            "{indent}{}: selects {selected}, epoch {:?}, attempt {:?}, marks per epoch {:?}, archived {}, heads {}",
            DEVICE_NAMES[dev],
            s.epoch(dev),
            s.group(dev).map(|(_, a)| a),
            s.devices[dev].hwm,
            id_list(s.devices[dev].archived, "h"),
            id_list(s.heads(dev), "r"),
        );
    }
    println!(
        "{indent}rotation: {:?}, rotation attempts {}",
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
    println!(
        "Bounds: MAX_EDITS {MAX_EDITS}, MAX_RESOLUTIONS {MAX_RESOLUTIONS}, MAX_ROTATION_WRITES {MAX_ROTATION_WRITES}, MAX_HEADER_REVISION {MAX_HEADER_REVISION}, MAX_RECORDS {MAX_RECORDS}, MAX_HEADERS {MAX_HEADERS}"
    );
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
