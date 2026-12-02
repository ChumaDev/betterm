# ADR 0011: Model gate and rule 12 for the sync protocol

Status: Ratified by the maintainer on the answers below, 2026-11-29. The points D2, D3, D8, D9, D10, D11, D12 and D13 were decided by the implementer on 2026-11-30, when the maintainer asked the implementer to decide them ("решай сам"). D3 and D8 depart from the wording of ruling 1B, and each of the five is marked where it applies. The maintainer can overturn any of them. This ADR closes the open details 32 and 34 of ADR 0007. Where it differs from ADR 0007's text, this ADR applies until ADR 0007 is rewritten.

**Maintainer answers (2026-11-29, verbatim).**
- Rule 12 (D3): keep rule 12 as written. Header selection reads no revision number. Two valid headers of the same key epoch are a header fork, which the user resolves; the device selects nothing until then. Rollback is detected by key epoch only, not by revision marks (ruling 1B). A header names the header it was built from, as a record names its parents. So a password change on top of a header is a successor, not a fork, and two headers built from the same parent are the fork. The protocol model does not pass under this rule yet (see D3). The committed model still selects by revision, so the CI gate checks the older rule until the open decision below is made.
- Sessions on lock (DESIGN 5.3): locking closes the open SSH and SFTP sessions in v0.1 (ruling 3A).
- Unlock cache (keychain): not in v0.1 (ruling 4B). A password is needed at every launch. ADR 0005's M1 cache line is superseded for v0.1.
- Gate (D5): the default run with one edit per device is the CI gate. The two-edit run is also required (ruling 5A), and the CI job `protocol-model-two-edits` runs it on the marker `[two-edit-model]` until it passes.

**Update (implementer, 2026-11-30).** The answer on rule 12 describes the model as it stood on 2026-11-29. The model in `models/protocol` now selects a header by key epoch and parent links only, and it passes the five properties of D5 at one edit. The ruling on rollback by key epoch only stands, and D8 applies it to manifests. The header fork rule, which the maintainer left open, is decided in D3.

## Context

ADR 0007 bars protocol code for sync until the model in `models/protocol` passes every invariant (its line 3, open details 32 to 34). The three open details were not closed, and the model's recorded status lines came from a failing run.

Two further conflicts block protocol code.

1. CLAUDE.md rule 12 says no sync, storage or merge decision reads a revision number. ADR 0007 reads `header_revision` to select a header (D-SELECT, open detail 35) and to detect rollback (the high-water marks, D-MARK).
2. The brief allows two edits per device. The model's default run uses one.

## Decisions

**D1. Re-encryption record ids are fresh and random (closes open detail 32).** ADR 0007 line 44 (Decided) says every record id is 16 random bytes, generated once and never derived from content. The derived id of open detail 32 is rejected. The model in `models/protocol/src/main.rs` now gives each re-encryption a fresh id, and a device writes at most one re-encryption of a record per epoch, which it checks by content: the only parent and the epoch. Two devices never write the same re-encryption, because each re-encrypts only its own records.

**D2. The header MAC covers the attempt id and the parent list (decided 2026-11-30; closes open detail 34; implemented in the local file, format version 2).** Each rotation attempt draws a 16-byte attempt id before its record is written (rule R3). The header carries the attempt id, and the header MAC covers it, so the server cannot change which records count as heads. A password change carries the attempt id of the header it changes. The header MAC also covers the header id and the parent list (D10). It also covers the record count of the file (amended 2026-11-30): without it, a file with its last record cut away and its count lowered verified, and the last edit vanished without an error. A folder header file holds no records, so its count is zero. This changes the MAC input, not the construction: it stays HMAC-SHA256 under the header MAC key (CLAUDE.md rule 1). ADR 0007's header MAC scope (its line 348) is superseded for this. The format change is Implemented (M1, local vault), and ARCHITECTURE section 5.1 states it.

**D3. Header selection reads no revision (rule 12). The header rule below is decided (2026-11-30). It departs from ruling 1B's wording.** ADR 0007's D-SELECT, D-MARK and D-ORDER, which read `header_revision`, are replaced. The rule, as the model checks it:

1. Every header names its parents: the leaves its writer had seen when it committed (rule C). So one writer never leaves two of its own headers as leaves.
2. A header is usable when it is visible and every header it names is usable, along the whole chain. A header whose ancestor is missing waits, as a record with a missing parent is PENDING (ADR 0007).
3. A leaf is a usable header that no usable header names.
4. The selected header is the leaf at the highest key epoch. Between leaves of that epoch, the one whose writer identifier sorts higher is selected. Identifiers compare as their 16 bytes, first byte first.
5. The other leaves at that epoch are archived for the user. The archive is a local notice, and it is not an input to the selection.
6. A password does not choose the header. The selected header is opened with the password the user types. A lost password change is re-applied by hand.
7. Two headers built from one parent at one epoch are a header fork. Rule 4 closes it.

No `RollbackDetected` is returned for a header, and no high-water mark is kept for headers. The rule reads `header_id`, `writer`, `parents` and `key_epoch` only.

Why this departs from ruling 1B. Ruling 1B says the device selects nothing until the user resolves a fork. Two devices that each wait for a user's pick would not converge on one header. The deterministic rule makes devices that see the same headers select the same one, and the user is still told which header was kept and can re-apply a lost change. If the maintainer prefers the user's pick, that is a resolution header that names every leaf. The model does not check it, so it would have to be modelled first.

How the rule got here, kept so the reasons stay visible:
- Fork rule B alone (the highest writer identifier among leaves, without naming every leaf) passed the model at one edit. A review then found that one writer could keep two leaves, and the tie was broken by slot order. Rule 1 removes that case.
- Rule 1 without rule 2 failed `one_leaf_per_writer`: a device that saw a child but not its parent counted two leaves of one writer. Rule 2, applied along the whole chain, removes it.

**D4. Record bytes are the encoding of the vault (Q1).** `betterm-sync` stores and returns the bytes of a record, a header and a manifest. It does not encode them. The vault encodes and decodes them with its existing codec, so there is one encoder. The `SyncBackend` operations take and return bytes, and `RecordEnvelope` stays the vault's type. `betterm-sync` has no dependency on `betterm-vault`, and `betterm-vault` depends on `betterm-sync`, so the direction does not change.

**D5. Gate status.** At the default bounds (one edit per device), the committed model checks the five properties below, and all hold. The run covers 150,079,969 distinct states (616,812,899 generated) in 8 minutes 45 seconds, with a peak of 2.44 GB resident, depth-first. The CI job `protocol-model` runs the same command.

- No lost edit: at quiescence, every record other than a rotation copy is a current head or the parent of a record both devices see.
- Convergence: at quiescence, both devices compute the same heads and select the same header. The check is over the visible set only.
- No header rollback: no device selects a header below the highest usable epoch it has. Rule 4 makes this hold by construction, so it is a regression guard.
- One leaf per writer: no device sees two leaves of one writer. This is what makes the writer identifier an order.
- No current use of a future epoch: a regression guard.

What the model does not check, so no text may claim it:
- Passwords and the unwrap of a header. A device's password is not modelled.
- Rotation forks: two rotation headers built from one base, each with its own Vault Key (ADR 0006, item 9). A rotation fork can orphan the losing attempt's records, and the model cannot produce that state. Rotation code stays blocked until it is modelled.
- The archive and the user notice, beyond rule 5.
- Manifests. The model has none, so D8 is not checked by it.
- Writer order: the model fixes DevA below DevB, while the real identifiers are random.
- Two edits per device (below).

The two-edit run (ruling 5A). The CI job `protocol-model-two-edits` runs on the marker `[two-edit-model]` in the head commit message, on a GitHub-hosted `ubuntu-latest` runner with 16 GB, and prints the peak memory. The run on commit 13db93c carried the marker. The GitHub runner killed it after 42 minutes (signal 9, out of memory), at a peak resident set of 15.7 GB on the 16 GB runner. It did not pass. The two-edit case is not checked, and no text may say it passed. The one-edit model reached 150 million states at 2.44 GB, so the two-edit space is likely much larger. If it exceeds the runner's memory, the next step is a symmetry or partial-order reduction that keeps every property, or a larger runner.

The model searches depth-first (`spawn_dfs`). On the earlier revision model at one edit, breadth-first peaked at 5.65 GB and depth-first at 0.61 GB, for the same 39,305,073 states. The visited set dominates the memory, at about 16 bytes a state.

**D6. Scope of the gate (Q14).** A folder backend that only stores and returns record bytes, and that makes the accept rule of ADR 0007 line 69 by content, is protocol code, so the gate applies. D5 meets it for the default bounds.

**D7. The record payload's revision copy is not checked (rule 12).** `Payload::check_against` used to reject a record whose payload copy of the revision differed from the envelope. That is a reject decision that reads a revision number, so the check no longer compares it. The envelope revision is under the AEAD associated data, so the copy adds no authenticity. The test `the_payload_revision_copy_is_not_checked` records the decision. Revisions remain in two places that decide nothing about acceptance: the merge numbers a resolved record as one more than the highest head (`settle.rs`), and the vault reports the revision of an item.

**D8. Rollback is detected by key epoch only. The manifest rollback mark is removed (decided 2026-11-30; applies ruling 1B to manifests).** ADR 0007 kept a device high-water mark on the manifest sequence and returned `RollbackDetected` below it. Rule 12 bars sync decisions that read a revision number, and ruling 1B says rollback is detected by key epoch only, not by revision marks. A manifest sequence is a counter of the same kind, so its mark goes. The sequence stays only as the `expected_sequence` write precondition (`PreconditionFailed`), which rule 12 allows. The "older vault state" screen (DESIGN 5.14) cannot be triggered under this rule and is not built in v0.1. Implemented (M1, folder): `check_manifests` and `folder_manifest_sync` keep no mark. The sequence of a new manifest is the highest sequence in the folder plus one, and the folder cannot check it, so it is only the name and the write precondition.

Residual risk, stated plainly: a server that replays an older manifest of the current key epoch is not detected in v0.1. The replayed manifest's heads still exist on the backend, so the device would apply them. THREAT_MODEL A4 and I25 record this as a known gap. The alternative is an explicit exception to rule 12 for manifests, which the maintainer can choose. I did not take that exception on my own, because it changes a binding rule.

**D9. The server checks `If-Match` only (decided 2026-11-30; M2).** A header write is checked by `If-Match`, and the server returns `412` when it is stale. Rule 12 allows that. The server stores the header as sent. The header carries `header_revision` R + 1 under the header MAC. No decision reads that value, so a client that writes another value changes only its own ETag, and no rule is broken. The `400 invalid_write` rules for `write_action`, `key_epoch` and the recovery wrap stay. The revision check (400 for a revision that is not R + 1) is removed from ARCHITECTURE 5.5 and 5.6 and from ADRs 0005 and 0006.

**D10. Header identity and parents (decided 2026-11-30; implemented in format version 2 for the local file and in the folder file names; the folder backend stores and lists headers (implemented, M1). The sync cycle that writes them is Planned, M1).** D3 needs a stable identity for each header and a list of parents. Each header write gets a random 16-byte `header_id`. A header names its parents by `header_id`, and it carries its writer's 16-byte identifier and its `attempt_id` (D2). The folder file name becomes `headers/header-<header_id as 32 lowercase hex digits>`, in place of `header-<header_revision>-<writer>` (ADR 0007, line 285). A name built from the revision would make the revision the identity of a header, which is the wrong basis. `header_format_version` becomes 2. The local vault file has version 1, with no parents and no attempt id. v0.1 has no released vault files, so the local vault is re-created with the new version and its known-answer vectors are regenerated in the same change.

**D11. The manifest write rule (decided 2026-11-30 by the implementer; departs from ADR 0007, line 179).** A device writes a manifest when one of its heads is listed by no current-epoch manifest in the folder. ADR 0007 says a device writes after a sync pass that created records and changed a head set. This rule writes in more cases: it also writes after a pass that only pulled a head that the folder's manifests do not list yet. Why it departs: a rule that compares with the newest manifest only never ends. A manifest lists only its writer's heads, so two devices whose heads each miss the other's write in turns, one manifest per pass, without end. The rule here compares with the union of the heads all current-epoch manifests list. The union only grows, because this code never removes a manifest, so each device writes until its heads are in it, and then it stops. The next sequence follows verified manifests only, and a manifest that does not decrypt is refused, not counted. `check_manifests` implements it. The tests `two_devices_that_each_miss_the_others_head_write_once_each_and_then_stop` and `a_damaged_manifest_and_one_with_a_huge_sequence_do_not_stop_the_manifest_pass` check it. The maintainer can overturn this.

**D12. Retry timing of the folder timer (decided 2026-11-30 by the implementer; fills ADR 0007, item 21).** The numbers that ADR 0007, item 21 proposes are used: the first retry after 30 seconds, doubling, capped at one hour, with jitter. The jitter is equal: a wait lies between half of the delay and the whole delay. Its spread comes from the device's writer identifier, which is random per device, so devices do not retry in step; no randomness source is needed. Three values are the implementer's: the bound of 12 retries, after which the timer waits for the idle interval and starts the run of retries again; the idle interval, which the caller passes and the tests set to five minutes; and the rule that only an unreachable folder is retried. An integrity failure and a locked vault do not retry (ADR 0007, Fail closed). `decide` in `crates/betterm-core/src/facade/sync_retry.rs` holds the rule, and `FolderSyncTimer` in `folder_timer.rs` runs it. The 24-hour count of a missing reference is not part of D12, and it still needs state that survives a restart (Planned, M1). The pass deadline is 120 seconds: a folder pass that runs longer counts as unreachable, so a folder that stops answering cannot hold the timer. The folder runs its file calls on tokio's blocking pool, which needs the `rt` feature of `tokio` in `betterm-sync`, and the core's timer needs its `time` feature. Two rules belong to the same decision. The core lets one folder operation of an open vault start at a time (ARCHITECTURE section 10). A call that a deadline cut may still finish and overlap the next pass at the storage level, and the writes that can overlap are safe to repeat: headers and records are identical by name, and a manifest whose name is taken is written under the next sequence. A trigger is a handle that any task can hold, because the timer holds `&mut self` during a wait. The 24-hour count for a missing reference is not part of D12. The maintainer can overturn any of these numbers.

**D13. The device's writer is local state (decided 2026-12-02 by the implementer; closes the M1 item "stores in its local state" of ARCHITECTURE section 5.1).** The writer that a device uses for its headers and manifests lives in a file beside the local vault file, `<vault file>.writer`, as 32 lowercase hex digits. It is created on first use, and it is never part of the vault file, which is copied between devices. A copy of the vault file therefore never brings another device's writer with it. The core's `create`, `restore` and `join` use it, and `Betterm::device_writer` gives it to a caller that builds a folder backend. Before this decision a restore generated a new writer on each call, which kept header writers distinct but gave a device no identity. The maintainer can overturn this location.

## Consequences

- Permitted now: the folder accept rule on record bytes (D7 included), and the byte-level storage of records.
- Permitted under D3, once the header format of D10 exists: header selection code, which reads `header_id`, `writer`, `parents` and `key_epoch` and never `header_revision`.
- Permitted under D8 and D9: manifest code that writes with the `expected_sequence` precondition and performs no rollback check, and server header writes checked by `If-Match`.
- Not permitted: rotation code, until rotation forks are modelled (the model does not check them). Also not permitted: any code that compares revisions for a decision.
- The one-edit run is the CI gate. The two-edit run is a manual check on the GitHub runner, with a memory note.
- ADR 0007's open details 32 and 34 are closed as far as D1 and D2 go. Open details 33 and 35 are closed by D3 and D8.
