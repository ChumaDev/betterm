# ADR 0009: Key derivation limits and secret memory

Status: Accepted, 2026-11-26. Amended 2026-11-26: the secret types in `betterm-secret`, the OPAQUE set and its constant and test, the argon2 pin, the RFC 9106 wording, and the status labels.

## Context

Argon2id runs in three places:

- The OPAQUE key stretching function for account login (ADR 0005). The parameters are compiled into the client. The server never supplies them and never changes them (ADR 0008).
- The folder-only Wrap Key, derived from the password and the parameters stored in the vault header (ADR 0005).
- The local unlock cache, derived from the password, a per-device salt and per-device parameters (ADR 0005).

The parameters are the main brake on offline guessing (THREAT_MODEL, section 6, offline brute-forcer). They also decide how much memory a device commits when it parses a header. A header can be written by whoever controls the file storage or the backend (THREAT_MODEL, section 6, sync server operator). Out-of-range values must therefore be rejected before any allocation.

The secret material is the master password, passphrases, private key bytes and snippet bodies. Those values are in process memory while the vault is unlocked. The residual exposure (swap, crash dumps, and the strings a webview holds) is recorded as a known gap, not treated as solved.

The M0 skeleton first used the OWASP minimum (19 MiB, t = 2, p = 1). The floor in `betterm-crypto` now matches this ADR (Implemented, M0). The Argon2id derivation functions are still `NotImplemented` until M1.

## Decision

### Argon2id parameters

- Algorithm: Argon2id, version 0x13, 32-byte output. Planned (M1).
- Salt: at least 16 random bytes per account or device (ADR 0002, THREAT_MODEL, section 6, offline brute-forcer). The minimum salt length is a module constant (`MIN_KDF_SALT_LEN`, Implemented, M0). The check that enforces it is Planned (M1).
- Memory cost `m` is in KiB, as the `argon2` crate expects.

Limits. All limit constants live in the `constants` module of `betterm-crypto` (`betterm_crypto::constants`, CLAUDE.md rule 14). Tests assert them against this table. Implemented (M0).

| Limit | Memory `m` | Iterations `t` | Parallelism `p` |
|---|---|---|---|
| Floor (minimum) | 64 MiB (65 536 KiB) | 3 | 1 |
| Ceiling (maximum) | 1 GiB (1 048 576 KiB) | 10 | 16 |

Defaults. Tuned by benchmark in M1. Each default always lies within the floor and the ceiling. The values are constants (Implemented, M0). The benchmark is Planned (M1).

| Profile | `m` | `t` | `p` |
|---|---|---|---|
| Desktop | 128 MiB | 3 | 4 |
| Mobile | 64 MiB | 3 | 2 |

Rules:

1. The client checks every parameter set against the floor and ceiling, and checks the salt length, before it allocates memory or creates an Argon2 context. A value outside the limits is a typed error. The error names the parameter that failed and carries no password, key or salt bytes. The bounds check is Implemented (M0) as `validate_kdf_params`, which returns `KdfParamsOutOfRange`. The salt-length check and the parameter name in the error are Planned (M1).
2. The check runs on every derivation: the folder vault header, the OPAQUE key stretching function, and the local unlock cache. A value that fails the check is never used. The folder and local entry points call `validate_kdf_params` first (Implemented, M0). The OPAQUE key stretching function calls it before the primitive (Planned, M1, wired in M2).
3. Changing a limit requires a new ADR. Changing a default requires an update to this ADR, with the benchmark result, and an updated test. The defaults can move within the limits without a new ADR. Decided (ADR 0009).

#### Rejected alternatives for the floor

- **OWASP minimum, 19 MiB with t = 2 and p = 1 (the earlier M0 code).** Rejected. That value suits a server-side password hash that sits behind a rate limit. A vault file or a header is offline material, so nothing limits the guesses. Memory cost is the parameter that limits parallel guessing on specialized hardware, and 19 MiB gives the attacker far more of it per dollar.
- **RFC 9106 first recommended option (2 GiB, t = 1, p = 4).** Rejected. It cannot run on the phones that M3 targets.
- **A floor of p >= 4.** Rejected. The mobile default uses p = 2. A floor on `p` would exclude constrained phones, and the security margin comes from memory and iterations.
- **RFC 9106 second recommended option as the floor (64 MiB, t = 3, p = 4).** Rejected. The floor's memory and iteration values equal those of this option, so it would not raise the floor. The option requires p = 4, and the mobile default of p = 2 would fall below such a floor. The floor allows p = 1, so that constrained phones are not excluded.
- **No ceiling.** Rejected. A hostile header could demand enough memory to crash a phone. The "reject before allocation" rule needs a bound to check against.
- **Parameters supplied by the server, with no client floor.** Rejected. A server could weaken the cost for every account. ADR 0005, ADR 0008 and THREAT_MODEL, section 8, forbid it.

### OPAQUE key-stretching set

One set of Argon2id parameters is used for every OPAQUE login and registration, on every client (ADR 0005):

| Parameter | Value |
|---|---|
| `m` | 64 MiB (65 536 KiB) |
| `t` | 3 |
| `p` | 2 |

Status: Proposed. The M1 benchmark confirms it before M2 ships, and the M3 phone check confirms it before v0.3 (Open details 1). It has the shape of the RFC 9106 second recommended option (m = 64 MiB, t = 3, p = 4), with p lowered to 2 for mobile. It lies inside the limits above.

The set is a module constant in `betterm_crypto::constants` (Implemented, M0). A test asserts its values against this section and checks that it passes `validate_kdf_params` (CLAUDE.md rule 14, Implemented, M0). The key-stretching call that passes the set to the primitive is Planned (M1, wired in M2).

The numbers match the mobile default, but the two values are separate constants. The OPAQUE set is part of the protocol and changes only as a migration (ADR 0005). The mobile default is a device setting and may move within the limits (Open details 6).

### Argon2 crate version

The argon2 crate version must equal the version that `opaque-ke` 4 uses (ADR 0005, open detail 11). Checked 2026-11-26: `cargo tree -i argon2` in a scratch project that pins `opaque-ke = "=4.0.1"` with the `argon2` feature shows `argon2 v0.5.3` under `opaque-ke v4.0.1`. `opaque-ke` 4.0.1 is the stable 4.x release. The registry also lists 4.1.0-pre.1, a pre-release, which is not used.

The workspace pins `argon2 = "0.5.3"` in `Cargo.toml`, so folder vaults and OPAQUE share one argon2 version (Implemented, M0). The Argon2id primitive that uses the pin is Planned (M1).

### Secret types

Two types in `betterm-secret` hold secret fields, and they are the only types for secret values (CLAUDE.md rule 4):

- `SecretString`: passwords, passphrases and snippet bodies that are text.
- `SecretBytes`: private key bytes and other binary secrets.

`betterm-secret` has no internal dependency. It depends on `zeroize` and `secrecy` only (ADR 0001). Its current dependency is `zeroize` (Implemented, M0). `secrecy` is not yet in the workspace (Planned, M1). The two types live in `betterm-secret`, not in `betterm-crypto` (Implemented, M0).

Both types:

- Zeroize their bytes on drop.
- Print exactly `[redacted]` from `Debug`. They implement no `Display`, no `Serialize`, and no `Clone` or `Copy`.
- Expose their contents only through a borrow, with a name that says so (`expose_secret`). A borrow is kept short, and its result is never logged, formatted or persisted.

The properties above are Implemented (M0) on the types in `betterm-secret`.

The key newtypes in `betterm-crypto` are `WrapKey`, `LocalUnlockKey`, `VaultKey`, `RecoveryKey`, `RecoveryAuthKey` and `ManifestKey` (CLAUDE.md rule 4). They are fixed 32-byte types. They zeroize their bytes on drop and print `[redacted]` from `Debug` (Implemented, M0).

Secret fields in `betterm-vault` use these types. The model structs that hold a secret field do not derive `Debug` (Implemented, M0).

### Secret fields and the in-memory index

- While the vault is unlocked, the in-memory index holds the non-secret fields: names, host names, ports, user names, tags, group names and snippet names. Host names are never logged (CLAUDE.md rule 5). Planned (M1).
- Secret fields are decrypted per operation. The code decrypts a field, uses it, and zeroizes it. A secret field never lives in the index. Planned (M1).
- Lock zeroizes the index and every cached key: the Vault Key, the Wrap Key, the Local Unlock Key and the Manifest Key (THREAT_MODEL, section 7.3). Planned (M1).

#### Rejected alternatives for secret handling

- **Plain `String` or `Vec<u8>`, with zeroization only in the key types.** Rejected. One forgotten copy in a struct leaks the secret, and nothing enforces the `Debug` and serialization rules. The types enforce them at compile time.
- **`secrecy::SecretString` as the public type.** Rejected as the public type. This decision fixes the `Debug` text and the trait set (no `Display`, no `Serialize`, no `Clone`). The implementation may hold its bytes in `secrecy` types.
- **Decrypt every field into the index at unlock.** Rejected. It is simpler for the UI. But every password and private key would stay in memory for the whole unlocked session, and a memory dump or swap page would contain all of them.
- **Decrypt the non-secret fields per operation too.** Rejected. Search, sorting and the sidebar need them in one place. The cost in latency and code is high, and the gain is small.
- **A native master password prompt on every platform.** Rejected for v0.1. It means one native input per platform before the first desktop release, the cost that ADR 0001 rejects for a small team. The webview gap is recorded instead.
- **Memory locking (`mlock`, `VirtualLock`) for every secret.** Deferred. See Open details, item 4.

### Known gaps

These residual risks are recorded as known gaps in THREAT_MODEL section 9. They are not mitigated by this decision.

- Swap and hibernation files can hold copies of memory pages that contained secrets.
- Crash dumps and core files can contain key bytes and secret fields.
- The webview holds the master password as JavaScript strings, and JavaScript cannot wipe them. ADR 0006 has the same gap for the recovery code.
- Allocator copies and the internal buffers of dependencies are not zeroized. THREAT_MODEL 7.3 already states this.

## Consequences

- The limit constants and `validate_kdf_params` are Implemented (M0) in `betterm-crypto`. The Argon2id bodies, the salt-length check and the error that names the failing parameter are Planned (M1).
- The `Debug` output of the key newtypes is `[redacted]` (Implemented, M0).
- Tests in `betterm-crypto` assert the limits and defaults in this table (Implemented, M0, in `constants.rs`). The known-answer vectors for Argon2id (RFC 9106) and HKDF are M1 work (Planned, M1).
- The mobile default fixes the cost of unlocking on a phone. The OPAQUE set fixes the cost of every login. The M3 phone check measures both (Planned, M3).
- THREAT_MODEL section 9 lists the known gaps above.
- The desktop and mobile defaults show up as read-only values in the master password Advanced disclosure (DESIGN.md, section 5.2). Planned (M1).

## Open details

1. **OPAQUE key stretching set.** Proposed: m = 64 MiB, t = 3, p = 2 (see the OPAQUE section above). The M1 benchmark confirms the set before M2 ships. The M3 phone check confirms it before v0.3. M3 comes after M2, so the phone check is not a precondition for M2 (ADR 0005, open detail 3). Changing the set later is a migration (ADR 0005). Planned (M1 benchmark, M3 phone check).
2. **Location of the OPAQUE constants.** Decided (ADR 0005): the OPAQUE ciphersuite wrapper and the set live in `betterm-crypto`, as module constants. The set is Implemented (M0) in `betterm_crypto::constants`, with its test. The ciphersuite wrapper is Planned (M2), with opaque-ke. `betterm-sync` carries OPAQUE messages and envelopes as opaque bytes and has no internal dependency (ADR 0001). `betterm-server` uses the ciphersuite type and never runs the key stretching function.
3. **Crate of the secret types, and betterm-ssh.** Resolved. `SecretString` and `SecretBytes` live in `betterm-secret` (Implemented, M0). `betterm-ssh` depends on `betterm-secret` (Implemented, M0), so it takes private key bytes as `SecretBytes`; that use is Planned (M1), with the SSH code. `betterm-core` copies the key into `SecretBytes` and zeroizes its own copy (Planned, M1). The plan to use `secrecy::SecretBox<[u8]>` is withdrawn.
4. **Memory locking.** Not in v0.1 (Decided, ADR 0009). Revisit in M1 for each platform, because the limits of `mlock` and `VirtualLock` differ, and mobile platforms restrict them further.
5. **Floor label.** Resolved. This ADR and the code state the floor by its numbers only: 64 MiB, t = 3, p = 1. No text labels the floor as an RFC 9106 profile. RFC 9106 gives no option with less memory than 64 MiB. Decided.
6. **Benchmark result.** The M1 benchmark may change the desktop or mobile default within the limits, and it may confirm or change the OPAQUE set (open detail 1). The result is recorded in this ADR, with the new test value. Planned (M1).
7. **argon2 version.** Decided (ADR 0005, open detail 11, and the section above): argon2 0.5.3 is the version that `opaque-ke` 4.0.1 uses with its `argon2` feature. The workspace pin is 0.5.3 (Implemented, M0). Repeat the `cargo tree` check when the pin changes and when `opaque-ke` is added or changed (Planned, M2).
