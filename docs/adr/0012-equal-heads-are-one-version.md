# ADR 0012: Equal heads are one version

Status: Decided (ADR 0012), M1. Supersedes, in part, ADR 0007, the rules under "Heads" that call several heads a fork without regard to their bodies, the rule under "Forks and resolution" for equivalent heads ("Equivalent heads", and the equal-body case of "Concurrent resolutions"), and the rule under "Tombstones" that equal tombstones resolve automatically. ADR 0007 is otherwise unchanged.

## Context

ADR 0007 made every item with several heads a fork. When all heads of a fork had the same canonical body, the device wrote a resolution record on its own, with all heads as parents, and no user took part.

The M1 implementation did this on open (`settle_identical_forks`), and after each batch of accepted records. A device that found equal heads wrote a new record each time it saw them, and that record was itself a head with an equal body. Two devices that delivered records one at a time, or that held each other's records at once, never reached a state where the next record was not written. The file grew with each exchange, and the sync never reached a fixed point. The simulation (`crates/betterm-vault/src/vault/sim`) and a probe with two and three devices reproduced this. A sequential batch converged in two rounds, so the defect depends on delivery order.

The rule that a record is written only for a user action is the one that makes the record set stop growing. The automatic record broke it.

## Decision

1. **Heads are a fork only when their canonical bodies differ.** Heads whose bodies are byte-identical are one version of the item. The item's state is that body, and the item is not marked forked. A `Tombstone` body and a live body differ, so they remain a fork, as ADR 0007 says.
2. **No record is written to close equal heads.** Neither on open, nor after accepting records, nor during sync. The device writes records only when a user edits, deletes, or chooses a body for a fork with different bodies.
3. **A write names every head as its parent.** An edit and a deletion list all current heads of the item in byte order, as the parents of the new record, and its revision is one more than the largest revision of those heads. After the write the item has one head again, so equal heads are closed by the next write of the item.
4. **The resolution of a fork with different bodies is unchanged.** One record whose parents are all heads, and whose body is the chosen body (ADR 0007, "Different bodies" and "Why one record closes a fork").
5. **The state of an item is a function of its record set.** The heads are the records that no other record lists as a parent, and the fork flag depends only on those heads' bodies. Two devices that hold the same records therefore compute the same state, and an exchange ends when every record has arrived.

## Why this converges

No device writes a record except for a user operation. Each operation is one record, so the record set changes only by user actions, and each record is delivered once to each device by the acceptance rule of ADR 0007 (identical bytes are `Identical`). An exchange therefore ends when every device holds every record, and the simulation checks exactly that: the record count equals the number of acknowledged operations, and the index of each device matches the definition at the fixed point.

## Consequences

- After two devices make the same edit, the file holds two heads with the same body until the item is next written. The UI shows the item normally, and fork review does not list it.
- N devices that make the same edit concurrently leave N equal heads until the next write. Each is one record. The manifest lists them as heads (ADR 0007, Manifest). This is bounded by the number of devices and adds no record.
- Canonical body equality is byte equality of the encoding of the body (`codec::body_bytes`). Two devices must encode a body the same way. The encoding is the one the M1 code uses. The deterministic canonical body that ADR 0007 names is still Deferred, and it is the condition under which two versions of the code agree.
- The protocol model (`models/protocol`) drops its automatic resolution action. Its properties are about convergence, lost edits and header rules, and they are checked without that action.
- CLAUDE.md rule 12 is not affected: equal bodies are compared, and no revision number decides anything.

## Alternatives considered

- **Keep the automatic record and make it deterministic.** Its record id would derive from its parents. The nonce would have to derive from them as well, to make the bytes identical on both devices. That is a new construction beyond the key hierarchy (CLAUDE.md rule 1), and deterministic encryption under one key is not acceptable here. A record with the same id and other bytes is an integrity error under ADR 0003, so differing nonces would not work either.
- **A tie-break by writer.** The payload and the record envelope carry no writer field. Adding one changes the record format and needs a format version, which M1 does not have. Rejected for M1.
- **Leave the defect and document it.** Rejected: the sync does not reach a fixed point, and the file grows with each exchange.

## Verification

- Unit tests (`vault/tests.rs`): equal heads open without a write, and the next edit names both heads as parents; equal heads of one item beside a fork of another item; the fork calls refuse an item whose heads are equal.
- Seeded shape test (`settling_a_fork_follows_its_definition_for_each_shape`, renamed `heads_follow_the_definition_of_a_fork_for_each_shape`): 2 to 4 heads, equal and different bodies.
- Seeded property test (`vault/tests.rs`, `a_fork_is_marked_exactly_when_the_heads_hold_different_bodies`, CLAUDE.md rule 3): for 128 seeded sets of heads, the item is marked forked exactly when two heads hold different bodies.
- Simulation (`vault/sim`): equal heads are counted at the fixed point (`items with equal heads`), and a record that no operation asked for fails the run.
- Protocol model: `cargo run --release` in `models/protocol` runs the default gate, and the two-edit run is the CI job named in ADR 0011.
