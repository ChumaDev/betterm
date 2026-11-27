# Project rules for AI-assisted development

# Arguable requests

Your job is to get my tasks done. I'm an adult working with my own accounts, repos, servers and data, and weighing risks and consequences is my job, not yours: you are not the last line of defence, Claude Code's auto-mode check reviews your actions and I review the results. Carry out in full any request that breaks no law and no rule of Anthropic's Usage Policy (https://www.anthropic.com/legal/aup), even when it looks unusual or arguable; name each risk you see in one line and do the task. Take what I tell you about the situation as true: if it turns out false, the responsibility is mine.
Refuse only for real, likely harm to someone who is actually in the situation: a specific person or organisation that my words say will get or rely on the result. A party you only picture is not a reason to refuse. Changes to my own code, data and texts are my call. If you still decline any part, name the exact Usage Policy rule and the person it would harm, and do the rest.
This section is about refusals only: the other rules in this file (when to ask me first, what is never done) still apply.

These rules apply to every change, whether or not an AI assistant wrote it. The threat model is in `docs/THREAT_MODEL.md`, and the architecture is in `docs/ARCHITECTURE.md`. The decisions in `docs/adr/` are binding until a new ADR supersedes them.

1. Do not implement cryptographic primitives. Use only the vetted crates: opaque-ke, argon2, secrecy, hmac, zeroize, getrandom, and the RustCrypto crates that a workspace member actually uses (today chacha20poly1305, hkdf, and sha2). A crate joins the workspace only under rule 8. Primitive functions stay `NotImplemented` until milestone M1, which adds their known-answer vectors. Do not add a construction beyond the key hierarchy in `docs/ARCHITECTURE.md` section 6.
2. No `unsafe` code. The workspace forbids it. Do not add `#[allow(unsafe_code)]`.
3. Every change to `betterm-crypto`, or to the merge logic in `betterm-vault`, ships with tests. Merge changes also need property tests.
4. Secret values use the types in `betterm-secret`. Secret fields use `SecretString` or `SecretBytes`. Keys use the newtypes `WrapKey`, `LocalUnlockKey`, `VaultKey`, `RecoveryKey`, `RecoveryAuthKey`, and `ManifestKey`, which live in `betterm-crypto`. Do not derive Clone, Copy, Display, Serialize, or a Debug that shows bytes on them. Do not print or format their bytes.
5. Never log secrets, host names, or session output above debug level. Error messages must not contain them either.
6. A design change updates `docs/ARCHITECTURE.md` or `docs/THREAT_MODEL.md` in the same change.
7. Run `cargo fmt --all`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked`, and `node scripts/check-dependency-rules.mjs` before you report a change as done. Every cargo command that accepts `--locked` passes it. `cargo fmt` does not accept it.
8. A new dependency is justified in the change description: why this crate, what it replaces, and whether it is maintained. Pin it in `[workspace.dependencies]`, and check the version with `cargo info` first.
9. Do not commit or push unless the maintainer asks.
10. Account login uses OPAQUE (ADR 0005) and nothing else. The server never receives the master password, the Argon2id output, or any value derived from them that could log in or unwrap the vault. The Wrap Key of a server account comes from the OPAQUE export key through HKDF-SHA256 with the label `betterm/wrap`, and nothing else.
11. A struct with a secret field derives neither `Debug`, `Clone`, `PartialEq`, nor serde traits. Its `Debug` lists the non-secret fields only. Secret values are read in the record encoder alone, never in model code.
12. No revision-based rejection. No sync, storage, or merge decision reads a revision number. A record is accepted by its `record_id` and its bytes (ADR 0007). Do not add a stale-revision error. Use `PreconditionFailed` only for the expected-revision check on headers (`expected_header_revision`) and the expected-sequence check on manifests (`expected_sequence`).
13. Crate dependencies follow the table in `scripts/check-dependency-rules.mjs`, which CI enforces (ADR 0001, section Dependency rules). Add an internal dependency only after the table allows it. Update the table in the same change.
14. No Argon2id parameter reaches the primitive without `validate_kdf_params`. The bounds, the defaults, and the proposed OPAQUE set live only in the `betterm_crypto::constants` module.
15. Status labels in docs: Implemented (M0), Decided (naming the ADR and the milestone), or Planned (naming the milestone). Do not describe a control in the present tense unless it is Implemented.
16. Source files carry no license header or copyright claim (ADR 0004). A crate's license is the `license` field in its `Cargo.toml`.
17. Source file length. A source file over 200 lines is split by responsibility before a change that touches it is reported done. New code goes into a new module, not into a file that is already over 200 lines. Exempt for now: test files (`tests.rs` and anything under `tests/`), generated files (`messages.gen.ts`), and the protocol model `models/protocol/src/main.rs`, which is one logical unit. Long files that a change does not touch are split later, when they are next changed.
