# ADR 0011: Model gate and rule 12 for the sync protocol

Status: Ratified by the maintainer on the answers below, 2026-11-29, except for the header fork rule of D3, which the implementer chose under the maintainer's delegation and the maintainer has not confirmed. The model with that rule passes every property at one edit (D5). It closes the open details 32 and 34 of ADR 0007. Where it differs from ADR 0007's text, this ADR applies until ADR 0007 is rewritten.

**Maintainer answers.**
- Rule 12 (D3): keep rule 12 as written. Header selection reads no revision number. Two valid headers of the same key epoch are a header fork, which the user resolves; the device selects nothing until then. Rollback is detected by key epoch only, not by revision marks (ruling 1B). A header names the header it was built from, as a record names its parents. So a password change on top of a header is a successor, not a fork, and two headers built from the same parent are the fork. The protocol model does not pass under this rule yet (see D3). The committed model still selects by revision, so the CI gate checks the older rule until the open decision below is made.
- Sessions on lock (DESIGN 5.3): locking closes the open SSH and SFTP sessions in v0.1 (ruling 3A).
- Unlock cache (keychain): not in v0.1 (ruling 4B). A password is needed at every launch. ADR 0005's M1 cache line is superseded for v0.1.
- Gate (D5): the default run with one edit per device is the CI gate. The two-edit run is also required (ruling 5A), and the CI job `protocol-model-two-edits` runs it on the marker `[two-edit-model]` until it passes.

## Context

ADR 0007 bars protocol code for sync until the model in `models/protocol` passes every invariant (its line 3, open details 32 to 34). The three open details were not closed, and the model's recorded status lines came from a failing run.

Two further conflicts block protocol code.

1. CLAUDE.md rule 12 says no sync, storage or merge decision reads a revision number. ADR 0007 reads `header_revision` to select a header (D-SELECT, open detail 35) and to detect rollback (the high-water marks, D-MARK).
2. The brief allows two edits per device. The model's default run uses one.

## Decisions

**D1. Re-encryption record ids are fresh and random (closes open detail 32).** ADR 0007 line 44 (Decided) says every record id is 16 random bytes, generated once and never derived from content. The derived id of open detail 32 is rejected. The model in `models/protocol/src/main.rs` now gives each re-encryption a fresh id, and a device writes at most one re-encryption of a record per epoch, which it checks by content: the only parent and the epoch. Two devices never write the same re-encryption, because each re-encrypts only its own records.

**D2. Attempt ids are drawn per rotation attempt (open detail 34, partly closed).** The model's rule R3 draws an attempt id before a rotation writes its record. The record and the committed header carry it, and only records of the selected header's attempt count as heads. ADR 0007's header MAC scope (its line 348, Decided) does not cover the attempt id. Until it does, a rotation's attempt id is unauthenticated, so rotation code is not written. That change is a crypto-scope change for the maintainer.

**D3. Header selection by key epoch only (rule 12, ruling 1B).** ADR 0007's D-SELECT and D-MARK, which read `header_revision`, are replaced. The rule is: among the visible, unarchived headers, the highest key epoch wins; two candidates at that epoch are a header fork, and the device selects nothing until the user resolves it. No high-water mark is kept, and `RollbackDetected` is not returned by any code. A header names the header it was built from, as a record names its parents, so a password change on top of a header is a successor, not a fork. The first model of this rule failed `no_lost_edit`: two password changes from one parent were a fork, and nothing resolved it. Fork rule B below resolves it, and the model with that rule passes (D5).

**Header fork rule (fork rule B; chosen by the implementer, not yet confirmed by the maintainer).** A header is a leaf when no visible header names it as its parent. Among the leaves at the highest key epoch, the header with the highest writer identifier is selected. The other leaves at that epoch are archived under their own names, and the user is told which header was kept. No `header_revision` is read. Why not option (a), where the user picks a header on each device: two devices could pick different headers and never converge, so the choice has to be a rule. This departs from ruling 1B's wording, that the device selects nothing until the user resolves the fork. The maintainer confirms this rule, or asks for option (a) with a resolution header that names every leaf as its parent; the model does not cover that yet.

**D4. Record bytes are the encoding of the vault (Q1).** `betterm-sync` stores and returns the bytes of a record, a header and a manifest. It does not encode them. The vault encodes and decodes them with its existing codec, so there is one encoder. The `SyncBackend` operations take and return bytes, and `RecordEnvelope` stays the vault's type. `betterm-sync` has no dependency on `betterm-vault`, and `betterm-vault` depends on `betterm-sync`, so the direction does not change.

**D5. Gate status.** At the default bounds (one edit per device) the committed model, which selects by fork rule B (D3) and reads no revision, passes every property: no lost edit, convergence, no header rollback, and no current use of a future epoch. The run covers 193,424,071 distinct states in 10 minutes 49 seconds, with a peak of 2.44 GB resident (depth-first). The CI job `protocol-model` runs the same command. The gate's default condition is met. The two-edit run is not measured for this model.

The model now searches depth-first (`spawn_dfs`). Measured at one edit, with the same 39,305,073 states and the same four results: breadth-first peaked at 5.65 GB resident, and depth-first at 0.61 GB. The breadth-first queue kept a full state and a copy of the action path for every pending state, and depth-first keeps only the current path. What remains is the set of visited fingerprints, about 16 bytes a state. The state record itself is not the bottleneck. The model with the parent link (ruling 1B) has 168,849,569 distinct states at one edit, and it peaked at 3.8 GB. The fork states make the space about four times larger, so the two-edit run needs the reduction described below.

A capped two-edit run (depth-first, stopped at 200,000,000 generated states) explored 38,004,094 distinct states in 2 minutes 33 seconds, at 0.61 GB resident. That is a partial search. Its four property results cover only the explored states and are not the exhaustive check, so they are not recorded as a pass. The total two-edit state count is still unknown.

The two-edit run that the brief allows is not complete. A breadth-first two-edit run in the CI job `protocol-model-two-edits` stopped after 2 minutes 16 seconds with a runner shutdown signal, which is consistent with memory exhaustion. The job now runs depth-first on the marker `[two-edit-model]`, on a GitHub-hosted `ubuntu-latest` runner with 16 GB, and it prints the peak memory. Until that run passes, the two-edit case is recorded as not run, and no text may say it passed. The two-edit state count is not measured. If the visited set exceeds the runner's memory, the next step is a symmetry or partial-order reduction that keeps every property, or a larger runner.

**D6. Scope of the gate (Q14).** A folder backend that only stores and returns record bytes, and that makes the accept rule of ADR 0007 line 69 by content, is protocol code, so the gate applies. D5 meets it for the default bounds.

## Consequences

- Code that the gate and this ADR permit: the folder accept rule on record bytes (identical, or Integrity when different), and the byte-level storage of records. The accept rule does not read a revision.
- Not permitted until the maintainer rules: rotation, the attempt id in the header MAC, rollback marks, and any code that compares revisions. Header selection follows fork rule B (D3) once the maintainer confirms it.
- The model's default run stays the CI gate. The two-edit run is a manual check with a memory note.
- ADR 0007's open details 32 and 34 are closed by this ADR as far as D1 and D2 go. Open details 33 and 35 stay open, as D3 says.
