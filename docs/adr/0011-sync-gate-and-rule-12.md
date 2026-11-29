# ADR 0011: Model gate and rule 12 for the sync protocol

Status: Decided by the implementer, pending the maintainer's ratification. It closes the open details 32 and 34 of ADR 0007 and states what the code may do before the maintainer rules on rule 12 (CLAUDE.md). It does not change ADR 0007's text. Where the two differ, this ADR applies until ADR 0007 is rewritten.

## Context

ADR 0007 bars protocol code for sync until the model in `models/protocol` passes every invariant (its line 3, open details 32 to 34). The three open details were not closed, and the model's recorded status lines came from a failing run.

Two further conflicts block protocol code.

1. CLAUDE.md rule 12 says no sync, storage or merge decision reads a revision number. ADR 0007 reads `header_revision` to select a header (D-SELECT, open detail 35) and to detect rollback (the high-water marks, D-MARK).
2. The brief allows two edits per device. The model's default run uses one.

## Decisions

**D1. Re-encryption record ids are fresh and random (closes open detail 32).** ADR 0007 line 44 (Decided) says every record id is 16 random bytes, generated once and never derived from content. The derived id of open detail 32 is rejected. The model in `models/protocol/src/main.rs` now gives each re-encryption a fresh id, and a device writes at most one re-encryption of a record per epoch, which it checks by content: the only parent and the epoch. Two devices never write the same re-encryption, because each re-encrypts only its own records.

**D2. Attempt ids are drawn per rotation attempt (open detail 34, partly closed).** The model's rule R3 draws an attempt id before a rotation writes its record. The record and the committed header carry it, and only records of the selected header's attempt count as heads. ADR 0007's header MAC scope (its line 348, Decided) does not cover the attempt id. Until it does, a rotation's attempt id is unauthenticated, so rotation code is not written. That change is a crypto-scope change for the maintainer.

**D3. No revision-based header selection and no rollback marks in code (rule 12).** Header selection by `header_revision` (D-SELECT) and the high-water marks (D-MARK, open detail 35) are not implemented. The model still checks them, because they are the decided specification, and the model's use of revisions is a documented conflict with rule 12. The maintainer decides one of the following: amend rule 12 for header selection, or replace D-SELECT with a rule that reads no revision (for example, a verified header of the highest key epoch, with a same-epoch fork left to the user). Until then `RollbackDetected` is not returned by any code.

**D4. Record bytes are the encoding of the vault (Q1).** `betterm-sync` stores and returns the bytes of a record, a header and a manifest. It does not encode them. The vault encodes and decodes them with its existing codec, so there is one encoder. The `SyncBackend` operations take and return bytes, and `RecordEnvelope` stays the vault's type. `betterm-sync` has no dependency on `betterm-vault`, and `betterm-vault` depends on `betterm-sync`, so the direction does not change.

**D5. Gate status.** At the default bounds (one edit per device) the model passes every property: no lost edit, convergence, no header rollback, and no current use of a future epoch. The run covers 39,305,073 states in about three minutes, and the CI job `protocol-model` runs the same command. The gate's default condition is met. The two-edit run that the brief allows is not complete. A two-edit run in the implementer's session was killed by the kernel at about 9.2 GB resident. That session's memory limit is below the machine's 16 GB, and the breadth-first search keeps every state, so the run was not finished. The repository is public, so a GitHub-hosted `ubuntu-latest` runner has 16 GB. The job `protocol-model-two-edits` runs the two-edit case there, and it prints the peak memory. It runs only when a commit message carries `[two-edit-model]`. Until that run passes, the two-edit case is recorded as not run, and no text may say it passed. If the 16 GB runner is too small, the state representation must shrink first.

**D6. Scope of the gate (Q14).** A folder backend that only stores and returns record bytes, and that makes the accept rule of ADR 0007 line 69 by content, is protocol code, so the gate applies. D5 meets it for the default bounds.

## Consequences

- Code that the gate and this ADR permit: the folder accept rule on record bytes (identical, or Integrity when different), and the byte-level storage of records. The accept rule does not read a revision.
- Not permitted until the maintainer rules: header selection, rollback marks, rotation, the attempt id in the header MAC, and any code that compares revisions.
- The model's default run stays the CI gate. The two-edit run is a manual check with a memory note.
- ADR 0007's open details 32 and 34 are closed by this ADR as far as D1 and D2 go. Open details 33 and 35 stay open, as D3 says.
