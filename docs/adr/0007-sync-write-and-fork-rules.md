# ADR 0007: Sync write and fork rules

Superseded in part by ADR 0011: header selection and the header rollback mark (D3), and the unlock cache (ruling 4B). Superseded in part by ADR 0012: heads with equal bodies are one version, and no record is written to close them. The rules under Heads, Forks and resolution (equivalent heads) and Tombstones (equal tombstones) are replaced. The manifest rollback mark is removed (ADR 0011, D8), and header file names change (ADR 0011, D10).

Status: Accepted by the maintainer, 2026-11-27. No external cryptographic review was done, by the maintainer's decision. Implementation gates: known-answer vectors for every primitive (M1), and no protocol code for sync until the model in models/protocol passes every invariant (open details 32 to 34 of ADR 0007).

## Context

ADR 0003 accepts a record when its bytes are new or identical. It rejects a record whose bytes differ, except for deterministic record IDs, where the writer must fetch and decrypt the stored record to decide whether the two versions match. Its fork resolution picks a winner for the original item and moves every losing head into a separate item with a derived identifier.

That design has three problems.

1. A resolution writes several records across several items: the winner, plus one separate item per losing head. The folder and S3 backends have no transaction. A crash or a partial sync between those writes leaves an item resolved and its separate item missing, or a separate item whose original was never resolved. ADR 0003 makes each write idempotent, but it does not make the set of writes atomic.
2. The winner is set by a rule the user never sees: the lowest record ID. The item shows a body that no person picked, and the body the user meant to keep moves into a separate item that the user must find and clean up.
3. Deterministic identifiers for resolutions and separate items add a second acceptance path. Every writer must implement the fetch, decrypt and compare step, and every backend must treat that path the same way. Each extra path is a place where backends can diverge.

Two further gaps are closed here. The record format of ADR 0002 shows `item_id` and `item_type` to every backend, and its AAD does not bind the envelope version, so a backend could change how a record is parsed. ADR 0003 also has no rule for a key rotation, so a record written under the old key and a record written under the new key cannot be told apart by their place in the sync.

The requirements that remain from ADR 0003 and the project goals are:

- Devices edit offline and merge without a central lock.
- No concurrent edit is lost silently.
- A deletion is not undone by a device that has not seen it.
- Backends differ in what they can enforce. The folder and S3 backends cannot offer conditional writes.
- A vault holds hundreds to low thousands of items, edited at human speed.

This ADR replaces the parts of ADR 0003 listed in its status line. It states the encoding, the record format, the write rule, the verification rules, the fork rules, the key epochs, the missing-reference rule, the manifest, the rollback marks, the header rule, the quota and the backend operations.

## Decision

### Encoding

Status: Decided (ADR 0007), M1.

- Identifiers are 16 bytes: `vault_id`, `record_id`, `item_id`, and the writer identifiers of the folder layout.
- Integers in AAD, manifests and headers are fixed-width and big-endian. `envelope_version` is u16. `key_epoch` and `header_format_version` are u32. Record `revision`, manifest `sequence` and `header_revision` are u64.
- Each record envelope is encoded as deterministic CBOR (ARCHITECTURE.md, section 14.2). Its integer fields have the value ranges above.
- `item_type` is one byte (ARCHITECTURE.md, section 14.2).

### Record format

Status: Decided (ADR 0007), M1.

Plaintext envelope fields, in storage order:

- `record_id`: 16 random bytes from `getrandom`, generated once for each record. It is never derived from content. Two records never share a `record_id`.
- `revision`: u64. One more than the largest parent revision, or 1 when there are no parents. It is informational. The payload repeats it, and verification compares the two. No acceptance, merge or rollback decision reads it (project rule 12).
- `parents`: zero or more record IDs, sorted by bytes, without duplicates, and never the record's own `record_id`.
- `key_epoch`: u32. The epoch of the Vault Key that encrypts the record (see Key epochs and rotation).
- `envelope_version`: u16. The layout of this envelope. Known values only.
- `nonce`: 24 random bytes.
- `ciphertext`: XChaCha20-Poly1305 under the Vault Key of `key_epoch`, with the AAD:

  `vault_id || key_epoch || envelope_version || record_id || revision`

  This AAD replaces the AAD of ADR 0002. `item_id` and `item_type` are not in the envelope.

Encrypted payload, which is the plaintext of `ciphertext`:

- `item_id`: 16 bytes, created with the item.
- `item_type`: one byte.
- `record_id`, `revision` and `parents`: repeats of the envelope fields.
- `body`: a tagged value, either `Item` (item content, ARCHITECTURE.md, section 7.3) or `Tombstone` (see Tombstones).

Binding `record_id` in the AAD removes the relabel attack. A backend cannot give a record another `record_id`, `revision`, `key_epoch` or `envelope_version` without the AEAD check failing. Because `item_id` is inside the ciphertext, a backend cannot move a record to another item. The AAD does not cover `parents`. A backend that edits the plaintext `parents` is caught by the repeated-field check in Verification, because the encrypted payload holds the true parents.

### Acceptance rule

Status: Decided (ADR 0007), M1.

The writer builds the complete record bytes once and stores them in a local outbox before any upload. Every backend applies the same rule to `put_record`:

1. `record_id` absent: store the record. Result `Created`.
2. `record_id` present and the bytes are identical: no change. Result `Identical`, which is a success.
3. `record_id` present and the bytes differ: result `Integrity`. Nothing is overwritten.

The outbox keeps the exact bytes. A retry after a timeout therefore sends the same bytes and falls under case 2. No rule in this ADR depends on revision numbers, epochs, timestamps or arrival order.

On a backend that cannot enforce case 1 atomically (see Backend operations), the local store also keeps the SHA-256 digest of each record it has accepted. A later response for the same `record_id` with different bytes is an Integrity error on the reading side.

### Verification

Status: Decided (ADR 0007), M1.

A record of the current epoch is verified when every step below passes. A failure at any step is an Integrity error for that record, except at step 2, which decides the epoch. A record that is not verified is not used for item state, heads or manifests.

1. The envelope is well formed: field lengths are correct, `envelope_version` is known, and `parents` is sorted, has no duplicates, and does not contain the record's own `record_id`.
2. The epoch is decided by comparing `key_epoch` with the header's current `key_epoch`. A value above the header's makes the record PENDING (see Key epochs and rotation). A value below the header's makes it superseded history. Steps 3 to 6 do not run for either. The device keeps the envelope and the ciphertext bytes. Superseded history is not used for item state, heads or manifests. This step needs the current header, so a device verifies no record before it holds one. While a header fork is open, no record is verified (Header fork).
3. AEAD decryption succeeds with the AAD above.
4. The payload's `record_id`, `revision` and `parents` equal the envelope fields. `item_id` and `item_type` exist only in the payload, so there is no envelope field to compare them with. The payload is their only source. Any mismatch is an Integrity error.
5. The payload body parses, its type is known, and `item_type` is a known value.
6. Every parent that the device holds, can open under the current key, and that is of the current epoch has the same `item_id` as the record. A parent of an earlier epoch cannot be opened under the current key and is skipped (Open details, item 18).

A verified record whose parent is not held does not change item state. The device fetches the missing parent (Missing references).

### Missing references

Status: Decided (ADR 0007), M1.

A missing reference is a `record_id` that the device does not hold after a pass, and that is either:

- a head that a manifest of the current epoch lists, unless the device holds it as a verified current-epoch record; or
- a parent that a verified record lists, unless the device holds it. A parent held as superseded history counts as held, because the device fetches it and keeps it (Open details, item 18).

A missing reference is PENDING, not an error. A listed head whose `key_epoch` is not the header's is handled the same way: it is PENDING under the 24-hour rule below, and after 24 hours it is an Integrity error. The current manifest lists only heads of the current epoch, so such a head breaks the manifest's own rule.

- A record or item that depends on a PENDING reference does not change item state.
- The device retries the fetch with exponential backoff and jitter. Proposed: the first retry after 30 seconds, doubling, capped at one hour (Open details, item 21).
- The 24-hour count starts at the first successful pass that finds the reference missing. Passes that fail with `Unavailable` do not start it. After 24 hours the item gets an Integrity error in the sync log, and the other items continue.
- If the record arrives later, it is verified, the item is computed again, and the error clears.
- The server backend never produces this state. The outbox pushes records in creation order, so a parent is stored before a child that the same device creates, and a manifest lists only records that are stored.

The clock sets only how long a device waits. It never orders records.

### Heads

Status: Decided (ADR 0007), M1.

A head is a verified current-epoch record that no other verified current-epoch record lists as a parent.

Heads are computed for one item at a time, over the verified current-epoch records whose decrypted `item_id` is that item. Records of an earlier epoch, and parents that the device does not hold, do not make a record a non-head, because the definition counts only verified current-epoch records.

- Verified current-epoch records of the item exist, but none is a head. This can only come from a parent cycle. It is an Integrity error for the item.
- One head: the item state is that head's body. A `Tombstone` body means the item is deleted.
- More than one head: a fork. It means that concurrent writes happened.

### Forks and resolution

Status: Decided (ADR 0007), M1.

The canonical body is the deterministic serialization of the body alone. Envelope fields and payload repeats are not part of it. Two heads are equivalent when their canonical bodies are byte-identical. Two `Tombstone` bodies are always equivalent.

**Equivalent heads.** When every head of a fork has the same canonical body, the device writes a resolution record automatically. Its `parents` are all the heads, and its body is the shared body. The record has the same shape as a manual resolution. No user action is needed.

**Different bodies.** This includes a live body and a tombstone. The UI shows the heads side by side. The user either picks one head's body or enters a combined body. The device then writes one resolution record: `parents` are all the heads, and the body is the chosen body. The selected body can equal one head's body. The record is still written, because it is what closes the fork.

Rules that apply to both cases:

- A fork never creates an item. The item count does not change because of a fork.
- Every head stays in immutable history, so no edit is lost. The UI can show the replaced heads from history.
- A device that applies a resolution record fetches all of its parents before it applies the record. A parent that does not arrive is PENDING (Missing references).

**Concurrent resolutions.** Two devices can resolve the same fork before they see each other's work. Both records list the same heads as parents. If the two bodies are equal, the next device resolves the pair automatically. If they differ, the user resolves again. A device that has pulled a resolution record and writes its own resolution lists every current head as parent, so the result is one head once it syncs. Two writers writing at the same time can start one more round, which is resolved the same way.

**Why one record closes a fork.** A resolution is one record, and every backend stores one record through one operation under the acceptance rule. No backend needs a transaction, a lock or a multi-object commit to apply a resolution. A crash can leave a fork unresolved, but it cannot leave a half-applied resolution, because no resolution is split across objects. Resolutions need no derived identifiers, so the fetch, decrypt and compare path of ADR 0003 goes away with them.

### Tombstones

Status: Decided (ADR 0007), M1.

- A deletion is a record whose body is a `Tombstone`. The body has no fields and carries no item content. The payload still carries `item_id` and `item_type`, so the record belongs to its item.
- The `parents` of a tombstone are all current heads of the item, so the deletion covers every known version.
- An edit made on a device that has not seen the deletion has the pre-deletion head as its parent. The tombstone and the edit are then two heads, which is a fork. The user resolves it. A delete never silently undoes an edit, and an edit never silently wins over a delete.
- A user who chooses to delete while a fork is open writes a tombstone resolution, with all heads as parents.
- Tombstones are never removed in v0.1. A device that was offline during a deletion cannot resurrect the item.
- Two tombstones have equal canonical bodies, so they resolve automatically.

### Key epochs and rotation

Status: Decided (ADR 0007, ADR 0006), M1 for folder vaults; M2 for the server.

- Each record and each manifest carries its `key_epoch`. The header carries the current `key_epoch`. An epoch is one Vault Key and the objects encrypted under it.
- A record or manifest whose `key_epoch` is greater than the header's current epoch is PENDING. It is kept in the local store, it does not change item state, and it takes no part in heads or manifest checks. It is not an Integrity error.
- A record whose `key_epoch` is lower than the header's epoch is superseded history. It is kept, it is not used for heads, it is not PENDING, and it is not an Integrity error. Only step 1 of Verification runs on it. A manifest whose `key_epoch` is lower is superseded history in the same way. Neither takes part in heads or manifest checks, and the current header does not require them to be decrypted (ADR 0006).
- A head that the current manifest lists, whose `key_epoch` is not the header's, is handled under Missing references.
- Rotation (ADR 0006) writes new records for every item and a new manifest, all under epoch N+1, and commits the header last. The header write with `key_epoch` N+1 is the commit point. A device that has not seen the commit treats N+1 objects as PENDING. A device that has seen it treats N objects as superseded history.
- The order of a rotation is the order of ADR 0006. The new Vault Key and the new recovery code are generated, and the new code is shown and its storage confirmed by the user before any upload. Then the records and the manifest go up under N+1. Then the step-up runs immediately before the header commit, which carries `key_epoch` N+1 and `header_revision` + 1. A stale or failed commit is retried from the current state. The device re-reads the current state, re-encrypts all records under the new Vault Key, uploads them, and retries the commit. It does not reuse the records of the failed attempt (ADR 0006, rotation step 5).
- A rotation that races a write under epoch N must not lose that write. On the server, the manifest condition of ADR 0006 makes the rotation restart when another writer has moved the manifest sequence. Folder backends cannot make that check. Before the commit, the rotating device therefore lists the records of each item again. If an item's epoch N heads are no longer the heads that its new record supersedes, the attempt stops and restarts from the current state (Open details, item 19).
- The epoch N+1 record of an item names as parent the item's epoch N head (ADR 0006, rotation step 2). A device that holds only the N+1 key cannot open that parent, so verification step 6 skips it (Open details, item 18).
- An attempt that does not commit leaves orphans: N+1 records and manifests that no header lists. A retry writes new records, and it does not use them. The device that started the attempt shows an abandoned attempt as one sync log entry. Other devices do not delete N+1 data they did not write. Orphans are garbage-collected later under the quota rules (Storage, quota and cursor). v0.1 defines no delete request, so the collection step is Planned with the compaction design (Open details, item 27).
- A write under epoch N after the commit is superseded history for every device that holds the N+1 header, so it does not enter the current state. The device that wrote it re-encrypts the edits that no N+1 record covers, as ADR 0006 open detail 6 describes (Open details, item 20).
- A device whose local unlock cache holds the Vault Key of an earlier epoch deletes that cache when it sees the header of the new epoch (Header check order). The next unlock needs the master password and, for a server account, an OPAQUE login that fetches the new wraps (ADR 0006).
- The header MAC covers `key_epoch` (Header). Records and manifests bind their `key_epoch` in their AAD. The manifest sequence is one counter across all epochs, and it is never reset.

### Manifest

Status: Decided (ADR 0007), M1 for folder vaults; M2 for the server.

- A device writes one manifest per vault version. It writes one after a sync pass that created records and changed the head set of at least one item, and only after every record it created in that pass is stored. The manifest `sequence` is the highest verified manifest sequence plus one. One counter runs across all epochs, and it is never reset.
- Plain fields, in storage order: `key_epoch` (u32), `sequence` (u64), `nonce` (24 bytes), `ciphertext`.
- Key: HKDF-SHA256 with the Vault Key of the epoch as input key material, `info = "betterm/manifest"`, no salt, 32-byte output.
- Cipher: XChaCha20-Poly1305 with a random 24-byte nonce. AAD: `vault_id || key_epoch || "manifest" || sequence`, with the widths of Encoding.
- Plaintext body: `sequence`, which must equal the sequence in the AAD, and `items`. Each entry is one item's `item_id` and its sorted list of head `record_id`s. Entries are sorted by `item_id`.

Verification of a manifest, before its sequence can move the high-water mark:

1. `key_epoch` is compared with the header's, as in step 2 of Verification. A higher value is PENDING. A lower value is superseded history.
2. Decryption succeeds and the body sequence equals the AAD sequence.
3. Every head the manifest lists is a verified current-epoch record that the device holds. A listed head that the device does not hold, or holds only with another epoch, is a missing reference (Missing references).
4. Records that verify but are not in the manifest are accepted. They are authentic, and they can be newer than the manifest.

A manifest's sequence becomes the device's high-water mark only when the manifest verifies and its `key_epoch` equals the header's epoch (steps 1 and 2 above). A pending head does not hold the mark back. A manifest that is PENDING or superseded is not decrypted and never moves the mark.

**Manifest forks.** On backends without conditional writes, two devices can write manifests with the same sequence. Both are verified. The next writer uses the highest verified manifest sequence plus one and builds the manifest from its own verified state. No user decision is needed. Each verified manifest is an authentic commitment to a set of records. It holds item identifiers and head identifiers, and no item content.

### High-water marks and rollback

Status: Decided (ADR 0007), M1.

- Each device stores, for each vault, the highest manifest sequence and the highest `header_revision` it has verified. These are the high-water marks.
- A manifest or header below its mark is a `RollbackDetected` error. Nothing from it is applied.
- A manifest or header at or above its mark is applied. The mark moves to its value after verification succeeds.
- The user may accept the older state. The mark is then lowered to that value, and the acceptance is recorded locally with both values. The sync log shows it. This never happens automatically.
- A header selected by a header fork is subject to the same marks (Header fork, step 5).
- A new device has no marks. It cannot detect a rollback from backend data alone. This limit is carried over from ADR 0003 (open question 9, signed checkpoints).

### Header

Status: Decided (ADR 0005, ADR 0006, ADR 0007, ADR 0008), M1 for folder vaults; M2 for the server.

The header holds, in plaintext: `vault_id` (16 bytes), `header_format_version` (u32), `header_revision` (u64), `key_epoch` (u32), and for folder vaults the Argon2id parameters and salt (ADR 0005). It also holds the password wrap and the recovery wrap, each with the `header_format_version` it was created under, and the header MAC.

- `header_revision` increases on every header write, including a password change. It is the expected value of a conditional write and the rollback mark. A password change keeps the KDF salt and the Argon2id parameters and changes only the Wrap Key (ADR 0005).
- `header_format_version` increases only when the header format changes. Each wrap binds it in its AAD (ADR 0006). A password change replaces only the password wrap and leaves the recovery wrap decryptable.
- **Header MAC.** Status: Decided (ADR 0007, Open details, item 28), M1 for folder vaults; M2 for the server. The MAC is HMAC-SHA256 over the input below. Its key is HKDF-SHA256 over the Vault Key, with `info = "betterm/header"`, no salt and 32 bytes. The input is the concatenation, in this order, of:
  - `vault_id` as 16 bytes;
  - `header_format_version` as u32 big-endian;
  - `header_revision` as u64 big-endian;
  - `key_epoch` as u32 big-endian;
  - `kdf_id` as one byte: 1 is Argon2id v1.3, and 0 is no KDF in the header;
  - `m` as u32 big-endian, in KiB;
  - `t` as u32 big-endian;
  - `p` as u32 big-endian;
  - `salt` as a u32 big-endian length followed by the bytes;
  - the password wrap as a u32 big-endian length followed by the bytes;
  - the recovery wrap as a u32 big-endian length followed by the bytes.

  For a server account, `kdf_id` is 0, `m`, `t` and `p` are 0, and `salt` is empty (Open details, item 28). The MAC does not cover the server's stored verifier for RecoveryAuthKey, because that verifier is not part of the header. The recovery response returns the full header, so a client that unwraps with the recovery wrap can check the MAC. The client checks it after it unwraps the Vault Key. A MAC that fails is an Integrity error for the header, and the header is not applied. The test vectors are Planned (M1).
- **Header check order.** Status: Decided (ADR 0007), M1 for folder vaults; M2 for the server. A device checks every header it reads in this order, including the headers of a fork.
  1. It compares the header's plaintext `key_epoch` with the `key_epoch` of its local Vault Key. A device that holds no Vault Key treats the header as higher and continues at step 3.
  2. If the header's `key_epoch` is lower, the header is superseded. The device does not verify its MAC and does not apply it.
  3. If the header's `key_epoch` is higher, the device deletes its local unlock cache (ADR 0006, Key epoch rules), asks for the master password, and unwraps the Vault Key with the password wrap, or with the recovery wrap on the recovery path.
  4. If the header's `key_epoch` is equal, the device uses the Vault Key it holds.
  5. The device verifies the header MAC under the Vault Key of the header's own epoch, obtained in step 3 or held in step 4. It never verifies a MAC with a key from an older epoch. Until this succeeds, the header is not applied and sync is PENDING.
  6. The header is applied under the high-water marks (High-water marks and rollback).
- Writes use `put_header(header, expected_header_revision)`. The server returns `PreconditionFailed` when `expected_header_revision` is stale.
- **Step-up on the server.** On the server, every `PUT /v1/vault/header` needs a step-up token (ADR 0008, Step-up enforcement). Its action is `password_change` for the commit of a password change (a write that carries a new password wrap from a staged registration), `recovery_auth_change` for the commit of a rotation (a write that carries a new RecoveryAuthKey), and `header_write` for any other header write. For a rotation, the client runs the step-up immediately before the commit request, not at the start of the rotation. For a password change, the step-up runs first (ADR 0008). The commit transaction consumes the token. Folder vaults have no server and no step-up.

**Header fork.** Two header writes can race on a backend without conditional writes, which are the folder and S3 backends. A header fork exists when the device holds two or more header files with the same `header_revision` and different bytes. The fork headers are those files, all at that revision. Header files of other revisions are not part of the fork, and the high-water marks govern them.

1. The device refuses all writes to the vault, header writes included, and reports the fork in the sync log. While the fork is open, it verifies no record and no manifest against any fork header. It keeps the bytes it fetches.
2. The device asks for the master password.
3. The password selects the candidates: the header files in `headers/` whose password slot unwraps with it and whose header MAC verifies after that unwrap. If exactly one candidate exists, it is selected. If more than one exists, the tie-break below selects one.
4. After the selection, every other candidate is moved into `headers/archive/`, under its own file name. It is not deleted, and the folder layout does not read it. Header files that are not candidates are kept as they are and reported to the user.
5. The selected header is applied under the header check order (Header) and the high-water marks (High-water marks and rollback). A selected header below the mark is `RollbackDetected`. The password choice does not accept the older state by itself.
6. If no header is a candidate, the password opens nothing: the user is told, nothing is archived, writes stay refused, and the device asks again. The recovery code is the other way to choose. It selects the candidates whose recovery wrap unwraps and whose header MAC verifies, under the same rules, with the recovery wrap in place of the password slot (ADR 0006).

**Tie-break.** Among the candidates, the header with the higher header_revision wins, and when two candidates have the same header_revision, the header whose writer identifier sorts higher wins. The fork headers share one `header_revision`, so the writer identifier decides between them. The writer identifier is a random 128-bit value that each device creates once and stores in its local state; it is part of the folder header file name. Two identifiers are compared as their 16 bytes, most significant byte first (Open details, item 30).

The user re-applies a lost password change or rotation by hand (ADR 0006). The procedure does not merge two headers. It answers the sync side of open question 12 in ARCHITECTURE.md, section 14.1. The screens that show the fork are not part of this ADR.

### Storage, quota and cursor

Status: Decided (ADR 0007), M2 for the server quota. Folder vaults have no quota.

- Quota: 64 MiB per account by default. The server configuration may change it. The quota counts the stored bytes of records, headers and manifests, including envelope fields.
- Headroom: one shared 1 MiB pool per account, above the quota. When a write would exceed the quota, a write of at most 4 KiB may still draw on the pool until the pool is full. The size limit applies to a record (including a tombstone or a rotation copy), a header or a manifest. Larger writes stop at the quota. The server applies this size test and not a type test, because it cannot tell record types apart (Open details, item 23).
- This is a recorded fairness trade-off, not a security control. A holder of a valid session can fill the pool with 4 KiB writes. Once the pool is full, a manifest above 4 KiB cannot be written. A vault of about 100 items with one head each reaches that size.
- Compaction is out of v0.1. It is a known gap that needs its own ADR before the server is widely deployed (ADR 0003, open question 10).
- Pull cursor: the server assigns each accepted record a sequence number inside a `BEGIN IMMEDIATE` write transaction. Sequences are contiguous and commit in order because writes are serialized. Moving to Postgres requires a commit-ordered outbox and a new ADR.
- The folder and S3 backends have no cursor. They list object names and diff them against the local set.

### Backend operations

Status: Decided (ADR 0007), M1 for folder vaults; M2 for the server. S3-compatible storage is Planned (ARCHITECTURE.md, section 11).

The backend trait has these operations:

| Operation | Result |
|---|---|
| `list_records(cursor)` | A page of record metadata (`record_id`, `revision`, `parents`, `key_epoch`, size) and the next cursor. For the server, the cursor is the sequence number. |
| `get_record(record_id)` | The stored bytes. |
| `put_record(record)` | `Created` or `Identical`. Different bytes give `Integrity`. |
| `get_header(revision: Option<u64>)` | The `VaultHeader` at `revision`. `None` means the current header. |
| `put_header(header, expected_header_revision)` | Success, or `PreconditionFailed` when `conditional_writes` is true and the expected revision is stale. |
| `get_manifest()` | The latest manifest bytes. |
| `put_manifest(manifest, expected_sequence)` | Success, or `PreconditionFailed` when `conditional_writes` is true and the expected sequence is stale. |
| `list_header_files()`, folder backend only | Every file in `headers/` as its `header_revision`, its `writer` and its parsed `VaultHeader`. The header fork procedure reads both files of a fork through it (Open details, item 29). The server has one current header and does not use it. |

Capability flag `conditional_writes`: true for the server, false for the folder and S3 backends. When it is false, the backend cannot check the expected value. Two writes can then both persist. For headers, the result is a header fork that the user resolves (Header fork). For manifests, the result is a manifest fork resolved by the highest verified manifest sequence plus one (see Manifest).

Folder layout:

- `records/<record_id as 32 lowercase hex digits>`: written under a temporary name and moved into place without replacing an existing file. A record file is never modified.
- `headers/header-<header_revision in decimal>-<writer>`.
- `headers/archive/`: header files archived by a header fork, under their own names (Header fork, step 4).
- `manifests/manifest-<sequence in decimal>-<writer>`.
- `writer` is the writer identifier: a random 128-bit value that each device creates once and stores in its local state. It is written as 32 lowercase hex digits. It is not the device name.
- A file that does not parse is reported and ignored, as in ADR 0003.

S3-compatible storage uses the same key layout. Records use a conditional create where the provider supports it. Where it does not, the digest rule of Acceptance rule applies.

### Sync errors

Status: Decided (ADR 0007), M1. The eight variants are unchanged. `PreconditionFailed` covers a stale `header_revision` and a stale manifest `sequence`. A pending record or reference is not an error, and it has no row here. Its rules are in Key epochs and rotation and in Missing references.

| Variant | Meaning | Client action |
|---|---|---|
| `Unauthenticated` | The session is missing, expired or revoked. | Stop network sync for the account. Keep local records unsynced. Ask for OPAQUE login. Do not retry until a new session exists. |
| `QuotaExceeded` | A write would exceed the quota, and the headroom pool does not admit it (larger than 4 KiB, or the pool is full). | Stop those writes. Keep records unsynced. Continue pulling. Show the quota state. Writes of at most 4 KiB keep going while the pool has room. Retry after the user frees space or the quota is raised. |
| `RateLimited { retry_after }` | The server limit was reached. | Wait at least `retry_after`, then send the same bytes again. Keep the unsynced queue. Show nothing unless it persists. |
| `TooLarge` | A record, header or manifest exceeds its size limit. | Do not retry the same bytes. Keep the local change, mark it blocked, and ask the user to shorten the item. |
| `PreconditionFailed` | The expected header revision or manifest sequence is stale. | Fetch the current object, verify it, and rebuild the write from the new state. A manifest write is retried automatically. A rotation restarts from the current state (Key epochs and rotation). Any other header write is not applied silently: the user repeats the change. |
| `Integrity` | Decryption fails, a repeated field does not match its envelope field, a `record_id` has different bytes, a header or manifest MAC fails, or a reference is still missing 24 hours after the first successful pass that found it missing. | Do not apply the object. For a record, quarantine it: keep its bytes, exclude it from heads, and show it in the sync log. For a header, do not apply it and report it. For a missing reference, mark the item in the sync log. Continue with the other records. Refetch once on the next pass. A repeated failure stays reported. |
| `RollbackDetected` | A manifest sequence or header revision is below its high-water mark. | Do not apply the older state. Keep the higher mark. Show the user the choice to accept the older state or to stop. Never automatic. |
| `Unavailable` | Network failure, timeout or server error. | Back off with jitter. Keep working offline. Change no state. |

## Consequences

- A user sees a fork as a choice, not as a new item. The UI must show the heads side by side and make the choice quick. Automatic resolution covers only identical bodies.
- No write spans more than one object, except rotation. A crash at any point leaves a state that is valid at that point: an unresolved fork, a record that waits for its parents, a manifest one sequence behind, or the orphans of a rotation that has not committed. The rotation commit is the header write.
- A header fork stops all writes on the device until the user enters a password that selects a header. That is the cost of an explicit choice in a rare case.
- History grows. Every superseded manifest and header also stays, and so do the records of earlier epochs. At 1,000 items with one head each, a manifest is about 38 KB. If superseded manifests are never deleted, the default 64 MiB quota holds about 1,700 of them. The compaction design must cover manifests, headers and earlier-epoch records. This is the largest open risk to the quota value.
- What the backend learns. It can read `record_id`, `revision`, `parents`, `key_epoch`, `envelope_version` and the ciphertext size of every record, and the size of every manifest. It cannot read `item_id`, `item_type`, deletion status, item content or manifest bodies. Parent links connect each item's records into one set, so the backend can count items and records per item, but it cannot name them. `key_epoch` shows how many rotations have happened.
- The manifest hides item identifiers and deletion status. Its committed head set lets devices detect an omitted head and a rolled-back state. It cannot hide the grouping that parent links show.
- A backend can hide records written after the last manifest. Devices cannot detect that without an external checkpoint (ADR 0003, open question 9). The threat model must state this.
- Concurrent resolutions and rotations can create a further fork. Convergence depends on devices pulling before they write. M1 property tests must cover two-device races, including the case where both resolutions choose the same body, and a rotation that races a write under the old epoch.
- The outbox makes retries idempotent. A crash after an upload and before the acknowledgement resends the same bytes, and the acceptance rule returns `Identical`.
- The fork rules, the heads computation, the manifest checks, the epoch decision and the header fork selection are pure functions of the verified record set, the header files and the current password choice. Missing references add a clock input and nothing else. These functions are the main target for the property tests required by project rule 3 and for the invariants in ARCHITECTURE.md, section 11.

## Open details

1. Encoding of `record_id`. Resolved by ARCHITECTURE.md, section 14.2: 16 raw bytes in bodies, and 32 lowercase hex digits in folder file names.
2. Canonical body serialization. Decided: deterministic CBOR (RFC 8949, section 4.2), with one encoding per value. The test vectors are Planned (M1).
3. Parent item check. Resolved here: Verification, step 6, with the epoch exception of item 18.
4. Size limits for `TooLarge`: proposed 256 KiB for a record and 1 MiB for a header or a manifest. No numbers are fixed yet.
5. Quota accounting. Resolved: the stored bytes, including envelope fields. The headroom is one 1 MiB pool per account and admits writes of at most 4 KiB (Storage, quota and cursor, and item 23).
6. Superseded manifests, headers and earlier-epoch records are kept in v0.1 and count against the quota. The compaction ADR must decide whether a backend may delete them once a newer object is stored. Rollback detection does not depend on old objects, because the marks are on the devices.
7. Manifest timing and the manifest-fork rule are as stated in Manifest. Both need property tests in M1.
8. Folder records are created under a temporary name and moved into place without replacing an existing file. Where S3 has no conditional create, the digest rule is the only check. A backend that overwrites an accepted record is detected on the next read, because the digest no longer matches.
9. Closed by ADR 0006. The recovery wrap binds `header_format_version`, which a password change does not change. A password change therefore leaves the recovery wrap decryptable, and the header rules above follow that.
10. Item identifiers in plaintext. Resolved: `item_id` and `item_type` are inside the encrypted payload (Record format). The manifest hides item identifiers. Parent links still show the grouping (Consequences). The change replaces the AAD of ADR 0002 and runs the heads computation after decryption.
11. Tombstone body is empty. The last live body stays in history. Restoring a deleted item is not part of v0.1.
12. Quarantined records are kept locally, excluded from heads, and listed in the sync log. They are removed when the user clears the log.
13. Writer identifier in folder file names: a random 16-byte per-device identifier, written as 32 lowercase hex digits, not the device name.
14. Cursor encoding and page size: the cursor is opaque to clients. The page size is set in M2.
15. High-water marks and record digests are stored in the local vault store. An attacker with write access to that store can reset them. This case belongs to the local-attacker model in THREAT_MODEL.
16. The sync error table above is the source for the client action table in ARCHITECTURE.md. ARCHITECTURE.md (sections 7.1, 7.2, 7.4, 7.5 and 8) and THREAT_MODEL (sections 7.4 to 7.6) repeat the old envelope, the old AAD and the old quota rule. They are updated in the same change that implements this ADR, as project rule 6 requires.
17. `envelope_version` binding. Resolved: the record AAD carries `envelope_version` (Record format). This replaces the AAD of ADR 0002. An unknown version is still an Integrity error (Verification, step 1).
18. A parent of an earlier epoch. A device that holds only the current key cannot open an earlier-epoch parent of an N+1 record, so step 6 of Verification is skipped for it. The device still fetches the parent, so that it counts as held. The backend cannot create such a link, because the child's payload, which holds the parents, is encrypted and checked by step 4. A writer who can create one holds the current key. Compaction must keep these parents fetchable. M1 property tests cover the case.
19. Rotation race. ADR 0006 restarts a rotation on a stale manifest sequence, which the server checks. Folder backends cannot check it. This ADR adds a re-listing of the records before the commit, and a restart when an item's epoch N heads have changed. The rule is decided. M1 property tests cover a rotation that races a write under the old epoch.
20. Writes under the old epoch after the commit. ADR 0006 open detail 6 re-encrypts the unsynced edits of a device that was offline during a rotation. That needs the plaintext of those edits. A device holds it only while it can still open its own old records, which depends on the old header and password. M1 must confirm the device path. Whether the server refuses epoch N writes after a commit is not decided here, and it is an M2 decision.
21. Retry timing for missing references. Proposed: the first retry after 30 seconds, doubling, capped at one hour, with jitter. The 24-hour count starts at the first successful pass that finds the reference missing. The numbers are checked in M1 and do not change the rule.
22. Parents under the same rule as heads. A parent that a verified record names and that the device does not hold is a missing reference, as a head that a manifest lists is. From the device's side both are the same case: the backend has not returned a record the device must have. A folder sync tool can deliver a child before its parent, so an Integrity error after one full pull would report false errors.
23. Headroom size test. ADR 0006 applies the same size test to rotation copies. This ADR applies it to manifests and headers too, because the server applies a size test and cannot tell types apart. A manifest above 4 KiB does not use the pool once it is full. A vault of about 100 items with one head each is over that size.
24. Epoch reading. Decided: PENDING applies to a `key_epoch` above the header's, and a lower value is superseded history. A reading that applied PENDING to any other value would make every superseded record PENDING after the first rotation. No device could finish a sync, because superseded records stay in history and are parents of the new records. This is the reading that ADR 0006, open detail 7, proposes. A manifest-listed head with another epoch is handled under Missing references.
25. Item identifiers in the payload have no envelope counterpart. Each repeated field must equal its envelope field. Only `record_id`, `revision` and `parents` are repeated in the envelope, so the check covers those three. The payload is the only source of `item_id` and `item_type`. Decided here.
26. Manifest `key_epoch`. Decided (Manifest): the manifest carries `key_epoch` in plaintext and binds it into its AAD. A device can then decide PENDING and superseded history without decrypting, as it does for records.
27. Orphan reclamation. ADR 0006 open detail 5 lets the writing device delete its orphans only if this ADR defines a delete request. Decided: v0.1 defines no delete request for records, manifests or headers. Orphans from failed attempts are garbage-collected later under the quota rules, but the collection step waits for a delete request in the compaction ADR (ARCHITECTURE.md, open question 10). Until then they stay and count against the quota.
28. **Header MAC scope and encoding.** Decided: the MAC covers `vault_id`, `header_format_version`, `header_revision`, `key_epoch`, `kdf_id`, `m`, `t`, `p`, `salt`, the password wrap and the recovery wrap, in the encoding of the Header section. It does not cover the server's stored verifier for RecoveryAuthKey. A change to the plaintext `key_epoch` therefore fails the MAC, and the header is not applied (Header check order). The encoding has no value for a server account, which holds no KDF in its header. Here `kdf_id` 0 means no KDF, with `m`, `t` and `p` set to 0 and an empty `salt`. The M1 test vectors record this reading. The test vectors are Planned (M1).
29. Header files on a folder backend. `get_header` returns one header, and a fork needs both files. The folder backend therefore also offers `list_header_files()` (Backend operations). It is a folder operation, and the server does not use it. It reads each file in `headers/` by its name and reports the file's `header_revision`, its `writer` and its parsed header. A file that does not parse is reported and ignored, as in ADR 0003.
30. **Tie-break in a fork.** Decided: the tie-break of Header fork selects among the candidates. The fork headers share one `header_revision`, so the writer identifier decides between them. Every device then makes the same choice without coordination. The other candidates are archived, and the user re-applies their changes by hand (ADR 0006).
31. Archive location. An archived header file is moved into `headers/archive/` under its own name. Moving it is the only change made to it. Compaction may delete archived headers later (open detail 6).
32. **Lost edit across a key rotation (found by the protocol model).** Open. The model in `models/protocol` finds a trace of eight steps in which an edit made under the old key epoch is lost. DevB commits a rotation to epoch 1. DevA, which has not yet read that header, writes an edit at epoch 0. Then DevA syncs the header, but never re-encrypts its own edit. After both devices converge, the edit is neither a head nor a parent. The fix is the rule in ADR 0006 open detail 6, which is still undecided: when a device reads a header with a higher key epoch, it re-encrypts each of its own records that is still a head or is unreferenced into the new epoch, as new records whose parent is the old record. The new `record_id` is derived from the old `record_id` and the new epoch, so two devices that re-encrypt the same record write identical bytes, and the accept rule treats the second write as identical. Until this rule is decided, the protocol can lose edits. This blocks M1 sync code.
   Model status, run of 2026-11-27: rule R1 is in `models/protocol` (action `Reencrypt`). `no_lost_edit` does not hold at bounds MAX_EDITS 1, MAX_RESOLUTIONS 1, MAX_ROTATION_WRITES 2, MAX_HEADER_REVISION 2. Its shortest trace is this item before the re-encryption has run, because quiescence does not wait for it. This item remains open.
   Resolved by D-MANDATORY; see open detail 36, subject to the stated assumption.
33. **Header selection can go back to an older key epoch (found by the protocol model).** Open. In a second trace, a header at epoch 1 is committed, and DevB then commits a password change at epoch 0 with the same header revision. The writer-identifier tie-break in open detail 30 selects the epoch-0 header, so the epoch-1 header is no longer used, and the password change is replaced without any notice. The proposed rule: a device never selects a header whose `key_epoch` is lower than the highest `key_epoch` among the headers it has verified. A header at a lower epoch is archived and reported to the user, in the same way as a header fork. Inside one epoch, the selection rule of open detail 30 applies unchanged.
   Model status, run of 2026-11-27: rule R2 is in `models/protocol` (selection floor). It does not close this item. At the same bounds, `convergence` and `no_header_rollback` fail on a trace in which DevA's own epoch-0 password changes (revisions 1 and 2) raise its high-water mark above the revision of the epoch-1 header, so DevA selects no header. Rules R1 to R3 do not change how the high-water mark is compared across epochs. This item remains open.
   Resolved by D-SELECT and D-MARK; see open detail 35.
34. **Records from an aborted rotation become heads (found by the protocol model).** Open. In a third trace, records written by an aborted rotation attempt at epoch 1 become current heads after a later attempt commits its own header at the same epoch. The proposed rule: each rotation attempt draws a random `attempt_id` before it writes any record. The attempt's records carry the `attempt_id`, and the committed header records the `attempt_id` of the attempt that produced it. Only records whose `attempt_id` equals the selected header's `attempt_id` count as heads. Records from other attempts stay unreferenced, and the orphan reclamation of open detail 27 applies to them. The model must be extended with these three rules and must pass `no_lost_edit` before M1 starts.
   Model status, run of 2026-11-27: rule R3 is in `models/protocol` (attempt ids, heads counted by attempt). It does not close this item. `no_lost_edit` also fails on a trace in which an aborted attempt's rotation copy is neither a head nor a parent, which is the orphan case that open detail 27 leaves in place. The run prints one trace per property, so it does not print this one. This item remains open.
   Resolved by D-SELECT and D-MARK; see open detail 35.
   Resolved by D-SCOPE for the model; see open detail 37.
35. **Header ordering (decided).** Decided (ADR 0007), M1 for folder vaults; M2 for the server. The maintainer delegated this choice, and it is made here on 2026-11-27. D-ORDER: a header is ordered by the triple (key_epoch, header_revision, writer identifier), compared in that order, and writer identifiers compare as in open detail 30. D-SELECT: a device selects, among the headers it has verified (the password slot unwraps and the header MAC verifies), the one with the highest key_epoch; within that epoch the highest header_revision; within equal revisions the highest writer identifier. This replaces the comparison of revisions across epochs in Header fork and in open detail 33. D-MARK: the high-water mark of header_revision is kept per key_epoch. A device compares a candidate's revision only with the mark of the candidate's own epoch, and a mark never decreases. D-SUPERSEDED: a verified header whose key_epoch is lower than the highest key_epoch the device has seen is superseded. It is never selected. It is archived under its own name in headers/archive/, and the user is told that a change made in the old epoch was superseded and must be re-applied. It is not dropped silently and it is not used. D-COMMIT: a device commits a header only at its own current epoch, and a commit at a lower epoch than the highest epoch it has seen is refused locally. Reason: revision numbers from different epochs are not comparable, because a change made under an old key can reach a higher revision than the rotation that replaced that key.
36. **Mandatory re-encryption (decided).** Decided (ADR 0007), M1 for folder vaults; M2 for the server. The maintainer delegated this choice, and it is made here on 2026-11-27. D-MANDATORY: a device that has selected a header with a higher key epoch than one of its own records must re-encrypt each of its own records that are still heads or are unreferenced, at the old epoch, into the new epoch, before it performs any other edit or sync step. This is a required protocol step, not an option. Reason: without the step, an edit made under the old epoch can be lost, as open detail 32 shows. Assumption: the re-encryption eventually happens. The model does not check this, because no liveness property is added in this pass. Consequence for the model: a state in which such a re-encryption is still pending is not quiescent, so quiescence requires that no device has a pending mandatory re-encryption.
37. **Scope of no_lost_edit (decided).** Decided (ADR 0007), M1 for folder vaults; M2 for the server. The maintainer delegated this choice, and it is made here on 2026-11-27. D-SCOPE: no_lost_edit checks every record except a RotationCopy record. A RotationCopy record is exempt from that check and from no other check. Every other record that is visible to both devices at quiescence must be a current head or the parent of a record visible to both devices. A RotationCopy record copies the body of an earlier record, and that earlier record stays in the history as a parent, so a copy that is not a head loses no content. This is the orphan case of open detail 34, which open detail 27 allows to remain until compaction. Reason: the property name and the open details describe user edits, and the orphan does not lose content. Scope note: the decision as recorded names Edit and Reencryption as the kinds of user content. A Resolution record also carries a body that the user chose, and the only exemption this decision allows is RotationCopy, so the check also covers Resolution records. Assumption, recorded: the orphan is later reclaimed under the quota rules. The model does not check reclamation.
