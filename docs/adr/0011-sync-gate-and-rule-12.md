# ADR 0011: Model gate and rule 12 for the sync protocol

Status: Ratified by the maintainer on the answers below, 2026-11-29, except for the open items: the header rule of D3, which the implementer chose on 2026-11-30 under the maintainer's standing delegation and which departs from ruling 1B's wording, and D8 and D9, which wait for the maintainer. It closes the open details 32 and 34 of ADR 0007. Where it differs from ADR 0007's text, this ADR applies until ADR 0007 is rewritten.

**Maintainer answers (2026-11-29, verbatim).**
- Rule 12 (D3): keep rule 12 as written. Header selection reads no revision number. Two valid headers of the same key epoch are a header fork, which the user resolves; the device selects nothing until then. Rollback is detected by key epoch only, not by revision marks (ruling 1B). A header names the header it was built from, as a record names its parents. So a password change on top of a header is a successor, not a fork, and two headers built from the same parent are the fork. The protocol model does not pass under this rule yet (see D3). The committed model still selects by revision, so the CI gate checks the older rule until the open decision below is made.
- Sessions on lock (DESIGN 5.3): locking closes the open SSH and SFTP sessions in v0.1 (ruling 3A).
- Unlock cache (keychain): not in v0.1 (ruling 4B). A password is needed at every launch. ADR 0005's M1 cache line is superseded for v0.1.
- Gate (D5): the default run with one edit per device is the CI gate. The two-edit run is also required (ruling 5A), and the CI job `protocol-model-two-edits` runs it on the marker `[two-edit-model]` until it passes.

**Update (implementer, 2026-11-30).** The answer on rule 12 describes the model as it stood on 2026-11-29. The model in `models/protocol` now selects a header by key epoch and parent links only, and it passes all five properties at one edit (D5). The ruling stands as written. The open decision it mentions, how a header fork is closed, is decided in D3 and waits for the maintainer.

## Context

ADR 0007 bars protocol code for sync until the model in `models/protocol` passes every invariant (its line 3, open details 32 to 34). The three open details were not closed, and the model's recorded status lines came from a failing run.

Two further conflicts block protocol code.

1. CLAUDE.md rule 12 says no sync, storage or merge decision reads a revision number. ADR 0007 reads `header_revision` to select a header (D-SELECT, open detail 35) and to detect rollback (the high-water marks, D-MARK).
2. The brief allows two edits per device. The model's default run uses one.

## Decisions

**D1. Re-encryption record ids are fresh and random (closes open detail 32).** ADR 0007 line 44 (Decided) says every record id is 16 random bytes, generated once and never derived from content. The derived id of open detail 32 is rejected. The model in `models/protocol/src/main.rs` now gives each re-encryption a fresh id, and a device writes at most one re-encryption of a record per epoch, which it checks by content: the only parent and the epoch. Two devices never write the same re-encryption, because each re-encrypts only its own records.

**D2. Attempt ids are drawn per rotation attempt (open detail 34, partly closed).** The model's rule R3 draws an attempt id before a rotation writes its record. The record and the committed header carry it, and only records of the selected header's attempt count as heads. ADR 0007's header MAC scope (its line 348, Decided) does not cover the attempt id. Until it does, a rotation's attempt id is unauthenticated, so rotation code is not written. That change is a crypto-scope change for the maintainer.

**D3. Header selection reads no revision (rule 12, ruling 1B), with the header rule below.** ADR 0007's D-SELECT, D-MARK and D-ORDER, which read `header_revision`, are replaced. The rule the model checks:

1. Every header names its parents: the leaves its writer had seen when it committed (rule C). So one writer never leaves two of its own headers as leaves.
2. A header is usable when it is visible and every header it names is usable, along the whole chain. A header whose ancestor is missing waits, as a record with a missing parent is PENDING (ADR 0007).
3. A leaf is a usable header that no usable header names.
4. The selected header is the leaf at the highest key epoch. Between leaves of that epoch, the one whose writer identifier sorts higher is selected. Identifiers compare as their 16 bytes, first byte first.
5. The other leaves at that epoch are archived for the user. The archive is a local notice and is not an input to the selection.
6. A password does not choose the header. The selected header is opened with the password the user types. A lost password change is re-applied by hand.
7. Two headers built from one parent at one epoch are a header fork. Rule 4 closes it.

No `RollbackDetected` is returned for a header, and no high-water mark is kept for headers.

Why not the user's pick, which ruling 1B's wording implies ("the device selects nothing until the user resolves the fork"): two devices that let each user pick could pick different headers and never converge. The rule above is deterministic, so devices that see the same headers select the same one. This departs from ruling 1B's wording. The maintainer confirms this rule, or asks for the user's pick instead. That option would need a resolution header that names every leaf, and the model does not check it.

How the rule got here, kept so the reasons stay visible:
- Fork rule B alone (the highest writer identifier among leaves, no naming of all leaves) passed the model at one edit. A review then found that one writer could keep two leaves, and the tie was broken by slot order. Rule 1 removes that case.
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
- Rotation forks: two rotation headers built from one base, each with its own Vault Key (ADR 0006, item 9). A rotation fork can orphan the losing attempt's records, and the model cannot produce that state. Rotation code is not written until it is modelled.
- The archive and the user notice, beyond rule 5.
- Manifests and the manifest rollback mark (D8).
- Writer order: the model fixes DevA below DevB, while the real identifiers are random.
- Two edits per device (below).

The two-edit run (ruling 5A). The CI job `protocol-model-two-edits` runs on the marker `[two-edit-model]` in the head commit message, on a GitHub-hosted `ubuntu-latest` runner with 16 GB, and prints the peak memory. The commit that adds this ADR carries the marker. Until that run passes, the two-edit case is not checked, and no text may say it passed. The two-edit state count is not measured. The one-edit model reached 150 million states at 2.44 GB, so the two-edit space is likely much larger. If it exceeds the runner's memory, the next step is a symmetry or partial-order reduction that keeps every property, or a larger runner.

The model searches depth-first (`spawn_dfs`). On the earlier revision model at one edit, breadth-first peaked at 5.65 GB and depth-first at 0.61 GB, for the same 39,305,073 states. The visited set dominates the memory, at about 16 bytes a state.

**D6. Scope of the gate (Q14).** A folder backend that only stores and returns record bytes, and that makes the accept rule of ADR 0007 line 69 by content, is protocol code, so the gate applies. D5 meets it for the default bounds.

**D7. The record payload's revision copy is not checked (rule 12).** `Payload::check_against` used to reject a record whose payload copy of the revision differed from the envelope. That is a reject decision that reads a revision number, so the check no longer compares it. The envelope revision is under the AEAD associated data, so the copy adds no authenticity. The test `the_payload_revision_copy_is_not_checked` records the decision. Revisions remain in two places that decide nothing about acceptance: the merge numbers a resolved record as one more than the highest head (`settle.rs`), and the vault reports the revision of an item.

**D8. The manifest rollback mark is open (for the maintainer).** ADR 0007 keeps a device high-water mark on the manifest sequence and returns `RollbackDetected` below it. Rule 12 bars sync decisions that read a revision number, and a manifest sequence is a counter of the same kind. Two options:
1. Keep the sequence only as the `expected_sequence` write precondition, which rule 12 allows, and drop the manifest mark. A server could then replay an older manifest with a valid MAC, so THREAT_MODEL A4 would need a new mitigation.
2. Keep the mark as a written exception to rule 12 for manifests, and state the replay threat it covers.

Until the maintainer rules, no manifest rollback code is written.

**D9. Server header rejection (M2, open).** ARCHITECTURE sections 5.5 and 5.6, and ADRs 0005 and 0006, have the server reject a header write whose `header_revision` is not R + 1 with `400 invalid_write`. That is a rejection on a revision value, beyond `PreconditionFailed`. Option: express it as the `If-Match` precondition and return `412`. Or the maintainer grants an exception. The server is not built (M2).

## Consequences

- Permitted now: the folder accept rule on record bytes (D7 included), and the byte-level storage of records.
- Header selection code may be written to D3 when the maintainer confirms the rule. Until then it is Planned (M1).
- Not permitted until the maintainer rules: rotation, until rotation forks are modelled; the attempt id in the header MAC (D2); manifest rollback code (D8); the server's R + 1 rejection (D9); and any code that compares revisions.
- The one-edit run is the CI gate. The two-edit run is a manual check on the GitHub runner, with a memory note.
- ADR 0007's open details 32 and 34 are closed as far as D1 and D2 go. Open details 33 and 35 are closed for headers by D3, pending the maintainer. The manifest part of open detail 33 stays open (D8).
