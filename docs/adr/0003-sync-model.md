# ADR 0003: Sync model

Status: Partly superseded by 0007

Replaced by ADR 0007. The sections and rules below are replaced. Their headings stay, each with a pointer, so that existing references still resolve:

- Records: the record fields, the deterministic record identifier exception and the parents rule (ADR 0007: Record format, Acceptance rule and Verification).
- Heads, and Fork resolution: the winner rule, the separate item for each losing head and the derived identifiers (ADR 0007: Heads, Forks and resolution).
- Tombstones: the deletion field and the rule that moved a deletion against a live body into a separate item (ADR 0007: Tombstones).
- Known-record tracking: the rule that an omitted held record is an integrity error (ADR 0007: Missing references).
- Backends: the operation list, the shared-folder file layout and the S3 key layout (ADR 0007: Backend operations and Folder layout).
- Consequences: the bullets on separate items for losing heads, the winner rule and the derived identifiers.

The rules that stand are Decided (ADR 0003 and ADR 0007), M1.

## Context

Betterm syncs one vault through four kinds of backend: the Betterm server, a shared folder (Syncthing, iCloud Drive, Dropbox, git), S3-compatible object storage, and WebDAV later. Every backend is untrusted for the contents of items, as ADR 0002 establishes.

The requirements are:

- Several devices edit the vault, sometimes while offline, and their edits must merge without a central lock.
- A concurrent edit to the same item must never be lost silently.
- A deletion must not be undone by a device that has not seen it yet.
- Backends have different capabilities. The shared-folder backend cannot offer compare-and-swap.
- The vault is small. A personal vault holds hundreds to low thousands of items, and humans edit them at human speed.

## Decision

### Records

Replaced by ADR 0007 (Record format, Acceptance rule and Verification).

Records are immutable. A change is a new record. Nothing is overwritten at the backend interface. This rule stands, and ADR 0007 keeps it.

### Heads

Replaced by ADR 0007 (Heads). A head is a verified current-epoch record that no other verified current-epoch record lists as a parent. The rules for one head and for several heads are in ADR 0007.

### Fork resolution

Replaced by ADR 0007 (Forks and resolution). Heads with identical canonical bodies resolve automatically. Heads with different bodies, including a live body and a deletion, need the user's choice. A fork never creates an item.

### Tombstones

Replaced in part by ADR 0007 (Tombstones). A deletion is now a record whose body has type `Tombstone`, with all current heads as parents. The rules that stand are that tombstones are never removed in v0.1, so an offline device cannot resurrect an item, and that deleted items are hidden in the UI.

### Local writes and local history

- A local edit creates a record whose parents are the item's current heads. The record is marked unsynced until the backend accepts it.
- The local store keeps every verified record it has seen. It does not keep only heads. This is what lets the device detect omissions (below).
- A record is written in the same local transaction as the update to the item's view, so a crash never leaves a record without its effect or an effect without its record.

### Known-record tracking and rollback

- Replaced by ADR 0007 (Missing references): a head or parent that a backend does not return is PENDING for up to 24 hours, and then it is an Integrity error for its item. The device never applies an omission silently.
- An older head returned by a backend does not replace a newer local state. The newer record is still held locally, so the older head is no longer a head, and the materialized state does not change.
- A new device has no history and cannot detect a rollback from the backend's data alone. This is a known limitation. Open question 9 covers signed head checkpoints.

### Backends

Replaced by ADR 0007 (Backend operations and Folder layout). The backends stay the same: the Betterm server, the shared folder, S3-compatible storage and WebDAV. WebDAV follows the folder layout of ADR 0007. The folder layout is no longer named by item identifier. Record files are named by `record_id` only.

A header fork (two devices change the header concurrently, for example during two password changes) is not resolved automatically. The client refuses writes, reports the fork and asks for the master password. The procedure is set in ADR 0007 (Header, Header fork), which answers the sync side of open question 12 in ARCHITECTURE.md, section 14.1.

### Why no CRDT in v0.1

- Items are small, and humans edit them rarely. Per-item forks that the user resolves cover the realistic concurrent cases and give the user a clear action.
- A CRDT stores operation or state metadata with the item. That metadata must be encrypted and synced, it grows with edit history, and it reveals edit structure to the backend in a form that is harder to bound than parents and revisions.
- Garbage collection is harder with a CRDT. The fork rules of ADR 0007 are small enough to test exhaustively with property tests. A CRDT would need comparable test effort plus a convergence argument for the record format.
- The model can be revisited when a real need for field-level concurrent edits appears, for example long snippets edited on two devices, where a whole-item fork is too coarse. Team vaults (M4 design) may also change the picture.

## Consequences

- History grows. Records and tombstones are never removed in v0.1, so storage use increases over time. A compaction design must exist before the server is widely deployed (M2 exit). Open question 10 tracks it.
- Clients store full record history locally. The cost is small for a personal vault, and it makes omission detection possible.
- The merge logic is pure and deterministic, which makes it the best candidate for property testing. M1 exit criteria require the invariants in ARCHITECTURE.md, section 11.
- A malicious backend can still drop a record that no client has fetched yet. The device cannot detect that without an external checkpoint. This limit is stated in the threat model.
