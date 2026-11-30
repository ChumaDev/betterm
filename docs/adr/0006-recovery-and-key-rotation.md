# ADR 0006: Recovery Key, recovery authentication and key rotation

Superseded in part by ADR 0011, D3: header selection and the header rollback mark. There is no unlock cache in v0.1 (ADR 0011, ruling 4B).

Status: Accepted by the maintainer, 2026-11-27. No external cryptographic review was done, by the maintainer's decision. Implementation gates: known-answer vectors for every primitive (M1), and no protocol code for sync until the model in models/protocol passes every invariant (open details 32 to 34 of ADR 0007).

## Context

ADR 0002 makes the Recovery Key an independent second path to the Vault Key. Several details were left open there:

- The code format and its checksum.
- How a server account is recovered without a password or a session. ARCHITECTURE section 14, question 3, asks for this before M2.
- How the Recovery Key is regenerated. Items are encrypted directly under the Vault Key (ADR 0002), so invalidating old ciphertext means re-encrypting every record. ARCHITECTURE section 14, question 13, asks for the procedure.
- Which counter the recovery wrap binds. A recovery wrap that bound `header_revision` would break on every password change. A password change changes that counter, and re-wrapping the recovery wrap would need the Recovery Key, which the device does not hold. The recovery wrap therefore binds no revision counter (see Decision).

This ADR supersedes the recovery parts of ADR 0002.

## Decision

### Recovery Key and code

Status: Decided (ADR 0006), M1 for folder vaults. Server accounts use the same code (M2).

- The Recovery Key is 32 random bytes from the platform random source, through `getrandom` in `betterm-crypto`.
- The code is the Recovery Key followed by 3 checksum bytes: the first 3 bytes of SHA-256 of the Recovery Key. The 35 bytes are encoded with RFC 4648 Base32, without padding, using the alphabet A-Z and 2-7. 35 bytes is 280 bits, which is exactly 56 characters, in 14 groups of 4. The length constants are Implemented (M0); the encoder is Planned (M1).
- The code is shown once, at vault creation, by the native app. Betterm does not store the code or the Recovery Key in any form, and it never sends either to a backend.
- There is no re-display. A lost code is replaced only by rotation. THREAT_MODEL section 7.7 states the same: nothing stores the code, so re-display is not possible.
- The checksum is checked locally before any request that uses the code.

### Header counters, key epoch and header MAC

Status: Decided (ADR 0006), M1.

- `header_revision` (u64) increases on every header write, including a password change. It is the If-Match value (ADR 0005) and the rollback high-water mark (ADR 0007).
- `header_format_version` (u32) is the header schema version. It changes only when the format changes. It is bound into every wrap's AAD (see Wraps and their AAD).
- `key_epoch` (u32) is the epoch of the Vault Key that the header commits to. It changes only in a rotation (see Rotation). The header MAC covers it.
- The header MAC covers, in this order, `vault_id`, `header_format_version`, `header_revision`, `key_epoch`, `kdf_id`, `m`, `t`, `p`, `salt`, the password wrap and the recovery wrap. The encoding is fixed by Open details 3. For a server account, the KDF fields hold the zero values of Open details 3, because the header holds no KDF parameters (ADR 0005).
- The MAC key is HKDF-SHA256 over the Vault Key, with info `betterm/header`, no salt and 32 bytes. The MAC is HMAC-SHA256 over the encoding. The `hmac` crate is justified under CLAUDE.md rule 8 in ADR 0008 (Dependency: hmac). ARCHITECTURE section 6 lists the label.
- The server's stored verifier for RecoveryAuthKey is not part of the header, and the MAC does not cover it. The server keeps it beside the header (Recovery authentication).
- The client computes the MAC on every header write. The server stores the MAC. It cannot compute or check the MAC, because it does not hold the Vault Key.
- A device checks `header_revision` against its high-water mark (ADR 0007). A new device has no high-water mark, and it trusts the first header it sees (ADR 0005).

### Header MAC checks

Status: Decided (ADR 0006), M1 for folder vaults; M2 for server accounts.

- A device checks the header MAC only after it has unwrapped the Vault Key with a path it holds: the Vault Key already unlocked in memory, the password wrap, or the recovery wrap.
- If the header's `key_epoch` is higher than the device's local epoch, the device does the following, in this order. It deletes its local unlock cache (ADR 0005, Local unlock cache). It asks for the master password. It unwraps with the password wrap, or with the recovery wrap on the recovery path. Only then does it verify the MAC under the new Vault Key. For a server account, the password path is an OPAQUE login, which yields the export key that the Wrap Key comes from (ADR 0005).
- Until that succeeds, the header is not applied and sync is PENDING.
- A device never verifies a MAC with a key from an older epoch.
- A MAC that fails after a successful unwrap is an Integrity error for the header, and the header is not applied (ADR 0007, Header).

### Header fork

Status: Decided (ADR 0006), M1 for folder vaults.

- Two header writes race when both are made against the same `header_revision`. A server account does not fork: the server checks If-Match, and the stale write gets `PreconditionFailed (412)` (ADR 0005). A folder backend cannot check the condition (ADR 0007, Backend operations), so both writes can persist as two header files.
- The writer identifier is a random 128-bit value that each device creates once and stores in its local state; it is part of the folder header file name.
- The client refuses further writes to the vault, reports the fork, and asks for the master password.
- The password is tried on each header. A header is a candidate when its password wrap unwraps with the password and its header MAC verifies under the Vault Key it yields (Header MAC checks). If no header is a candidate, the password opens nothing. The user is told, nothing is archived, writes stay refused, and the client asks again.
- If exactly one header is a candidate, it is selected. If more than one is, the following rule selects one. Among the candidates, the header with the higher header_revision wins, and when two candidates have the same header_revision, the header whose writer identifier sorts higher wins.
- Once a header is selected, every other candidate is archived under headers/archive/ with its own name. Nothing is deleted. Header files that are not candidates are kept as they are and reported to the user.
- The selected header is applied under the checks of Header MAC checks and the high-water marks of ADR 0007. A selected header below a mark is `RollbackDetected`, and nothing from it is applied.
- The recovery code selects a header the same way, with the recovery wrap in place of the password wrap (Restore on a new device).
- The user re-applies a lost password change or rotation manually, against the winning header.

### Wraps and their AAD

Status: Decided (ADR 0006), M1; for server accounts, M2.

- **Password wrap.** The Vault Key is wrapped under the Wrap Key with XChaCha20-Poly1305 and a random 24-byte nonce. The AAD is `vault_id || "password" || header_format_version`.
- **Recovery wrap.** The Vault Key is wrapped under the Recovery Key with XChaCha20-Poly1305 and a random 24-byte nonce. The AAD is `vault_id || "recovery" || header_format_version`.
- Each wrap stores the `header_format_version` it was created under, and it binds that stored value into its AAD. A changed stored value makes the wrap fail to decrypt, which keeps the rule of ADR 0007 that a changed format version breaks decryption.
- A password change replaces only the password wrap. The recovery wrap is not touched, so recovery wraps survive password changes.
- A format migration re-wraps the password wrap only, which needs the password the user types. The recovery wrap keeps its stored version until the code is rotated. A format migration therefore never needs the Recovery Key.
- On a server account, the password wrap is wrapped under the Wrap Key of the OPAQUE registration that the server holds. A new Wrap Key comes only with a new registration, so a password wrap under a new Wrap Key is written together with that registration, in the password change flow of ADR 0005. A format migration of a server account is therefore a password change. A rotation keeps the Wrap Key and the registration, and it rewraps the Vault Key under the same Wrap Key.

### Recovery authentication (server accounts)

Status: Decided (ADR 0006), M2.

- RecoveryAuthKey = HKDF-SHA256(Recovery Key, no salt, info `betterm/recovery-auth`), 32 bytes. The client derives it. HKDF is one-way, so the server cannot derive the Recovery Key from it.
- At account creation the client sends RecoveryAuthKey over TLS with the registration. The server draws a random salt of at least 16 bytes and stores the salt and SHA-256(salt || RecoveryAuthKey). It does not store RecoveryAuthKey itself.
- The hash is fast on purpose. The Recovery Key is 256 random bits and cannot be guessed, so Argon2 on this path would add cost without benefit.
- The comparison is constant-time.
- The only route that changes RecoveryAuthKey is the rotation commit, `PUT /v1/vault/header` with `write_action` `recovery_auth_change` (ADR 0005). That write stores the new verifier in the same transaction as the new header and the new recovery wrap. No other route changes it, and the reset routes leave it unchanged.

### Recovery endpoint

Status: Decided (ADR 0006), M2.

- `POST /v1/account/recovery` takes the identifier and RecoveryAuthKey in the body. No password and no session are involved.
- On a match, the response carries the full header: `vault_id`, `header_format_version`, `header_revision`, `key_epoch`, the KDF fields (zero for a server account), the password slot wrap, the recovery slot wrap and the header MAC. It carries no OPAQUE registration record and no RecoveryAuthKey verifier. A client that unwraps with the recovery wrap needs the password slot wrap to check the MAC, which covers it. The password wrap gives no password test to the caller. It opens only with the export key, which needs the password and the server's OPRF key, and the caller has neither.
- Without a match, a known and an unknown identifier get the same response: the same status, headers, body shape and timing bucket. A rate-limited request gets the same 429 body (ADR 0008).
- The rate limit follows ADR 0008: failed attempts only, keyed by client IP and identifier hash. The Recovery Key is 256 bits, so the limit prevents enumeration and denial of service. It does not protect the code.

### Reset route (server accounts)

Status: Decided (ADR 0006), M2.

- The reset is two routes. `POST /v1/account/recovery/reset/registration` runs the registration stages `evaluate` and `upload`. `POST /v1/account/recovery/reset` is the commit. `POST /v1/account/recovery/reset/registration` and `POST /v1/account/recovery/reset` are authenticated by RecoveryAuthKey, take no step-up token, change the password slot and the OPAQUE registration, and revoke all sessions. This is the one exception to the step-up rule. Neither takes a session, because a user who lost the password cannot complete an OPAQUE login.
- The inputs at each step are the identifier, RecoveryAuthKey, the header from the recovery endpoint (its `header_revision` R, its `key_epoch` N, its recovery wrap, its password wrap and its MAC), and the Vault Key that the device unwrapped from the recovery wrap.
- The steps run in this order.
  1. **Evaluate.** `POST /v1/account/recovery/reset/registration` with the body `{"stage": "evaluate", "identifier": ..., "recovery_auth_key": ..., "registration_request": ...}`, where the registration request is for the new password. The response is `{"staging_id": ..., "registration_response": ...}`.
  2. **Finish locally.** Finish the OPAQUE registration with the new password. This yields the registration upload and the new export key E_new. Derive W_new = HKDF-SHA256(E_new, `betterm/wrap`, no salt), and zeroize E_new. Wrap the Vault Key under W_new with AAD `vault_id || "password" || header_format_version`. Build the new header with the same `vault_id`, `header_format_version`, `key_epoch` and recovery wrap bytes, the new password wrap, and `header_revision` R + 1. Compute its MAC under the Vault Key.
  3. **Upload.** `POST /v1/account/recovery/reset/registration` with the body `{"stage": "upload", "identifier": ..., "recovery_auth_key": ..., "staging_id": ..., "registration_upload": ...}`. The response is 204.
  4. **Commit.** `POST /v1/account/recovery/reset` with the body `{"identifier": ..., "recovery_auth_key": ..., "staging_id": ..., "header": <the new header>, "header_mac": ...}` and `If-Match: "R"`. The response is 204.
- The server checks RecoveryAuthKey in constant time. A mismatch gets `401 recovery_failed`, the same as the recovery endpoint. The commit then applies, in one transaction, the staged registration, the new password wrap and the new header MAC, with `header_revision` set to R + 1. It revokes every session and every outstanding step-up token, deletes the staged registration, and returns no session.
- The server refuses the commit with `412` if If-Match is stale, with `400 invalid_write` if `key_epoch` or the recovery wrap differs from the stored one (the revision is not checked, ADR 0011, D9), and with `409 registration_missing` if the staged registration is missing or expired. The reset does not change the verifier, the Vault Key or the recovery wrap.
- The reset is rate-limited like the recovery endpoint (ADR 0008).
- This answers ARCHITECTURE section 14, question 3, for server accounts.

### Restore on a new device

The two restore paths have different milestones, because only the folder path needs no server (ARCHITECTURE section 13).

Server account. Status: Planned (M2). The clean-profile restore of a server account is the M2 exit test.

1. The user enters the server address, the identifier and the code. The client checks the checksum, derives RecoveryAuthKey, and calls the recovery endpoint.
2. The client unwraps the Vault Key with the recovery wrap, and then checks the header MAC (Header MAC checks).
3. The client sets a new master password with the reset route (Reset route).
4. The device creates its device salt and local unlock cache (ADR 0005).

Folder vault. Status: Planned (M1). The clean-profile restore of a folder vault needs no server and is the M1 exit test.

1. The user chooses the folder and enters the code. The client reads the header, checks the checksum, unwraps the Vault Key with the recovery wrap and checks the header MAC. No server and no RecoveryAuthKey are involved.
2. The user sets a new password. The client writes a new password wrap and a new header, with `header_revision` increased and the MAC recomputed, under the header fork rules (Header fork). The KDF salt and parameters are kept, as in a password change (ADR 0005).
3. The device pins the KDF parameters on the first verified unlock (ADR 0005).

The code does not change on restore, and neither does the Vault Key.

### Password change

Status: Decided (ADR 0006), M1 for folder vaults and M2 for server accounts.

A password change replaces the password wrap and, for a server account, the OPAQUE registration. It increments `header_revision` and recomputes the header MAC. It is guarded by If-Match on `header_revision` (ADR 0005). For a server account the change runs the flow of ADR 0005 (Password change): a step-up login for action `password_change` with the current password comes first, then the registration stages, then the header commit. The Vault Key, `key_epoch` and the recovery wrap do not change. For a folder vault the KDF salt and the Argon2id parameters are kept, and only the Wrap Key changes, because the password changed. The new header is written under the header fork rules (Header fork).

### Key epoch rules

Status: Decided (ADR 0006, ADR 0007), M1 for folder vaults; M2 for the server.

- A head is a verified current-epoch record that no other verified current-epoch record lists as a parent (ADR 0007, Heads).
- A record or manifest whose `key_epoch` is greater than the header's current epoch is PENDING. It is kept, and it takes no part in heads or manifest checks.
- A record whose `key_epoch` is lower than the header's is superseded history. It is kept, it is not used for heads, it is not PENDING, and it is not an Integrity error. The current header does not require it to be decrypted (ADR 0007, Verification).
- A head listed in the current manifest whose `key_epoch` differs from the header's epoch counts as PENDING under the 24-hour rule of ADR 0007 (Missing references), and it becomes an Integrity error after that rule. The current manifest lists only heads of the current epoch.
- A device whose cached Vault Key has a lower key epoch than the header's deletes its local unlock cache when it sees the new epoch. Its next unlock needs the master password and, for a server account, a server login, to fetch the new wraps (ADR 0005, Local unlock cache; Header MAC checks).

### Rotation (regenerating the code)

Status: Decided (ADR 0006), M1 for folder vaults and M2 for server accounts.

Preconditions:

- The device is unlocked.
- No item has a fork. Rotation starts only when every item has one head (ADR 0007). The user resolves forks first.
- For a server account, the server is reachable.
- The quota has room for one more copy of the live records (see Consequences).

Epochs and order. The header holds the current `key_epoch`, N. Rotation writes all new data under epoch N+1 first and commits the header last. The commit is one header write whose derived action is `recovery_auth_change`, because it carries a new RecoveryAuthKey verifier (ADR 0005). It needs no `password_change` token, because re-wrapping the password wrap is not a password change. On a server account the step-up login runs immediately before the commit, because its export key re-wraps the password slot. The steps run in this order.

1. Generate a new Vault Key and a new Recovery Key. The new Vault Key is the key of epoch N+1.
2. Show the new Recovery Key and require the user to confirm that it is stored. The confirmation is the one of Open details 2. The rotation continues only after the confirmation. The code is shown before any upload, so the user has stored it before any header can use it.
3. Upload the new data under epoch N+1. For each item, write one new record under the new Vault Key, with `key_epoch` N+1. Its body is the item's current state, live or tombstone. Its parent is the item's single head, and its revision is one more than the head's revision (ADR 0007). Its `record_id` is new and random. Then write a new manifest under the new Vault Key, with `key_epoch` N+1. Its sequence is the highest verified manifest sequence plus one, and it lists the new heads. On the server the write is conditional on the expected sequence, so a concurrent update fails it with `PreconditionFailed (412)`, and the rotation restarts from step 5. A folder backend cannot make this check, so a manifest fork resolves by the highest verified manifest sequence plus one (ADR 0007).
4. Commit. The device reads the current header and records its `header_revision` as R. It lists the records of each item again. If an item's epoch N heads have changed, the attempt restarts from step 5 (ADR 0007). Otherwise the device runs the step-up immediately before the commit request. For a server account, the user enters the master password, and the client runs the step-up login for action `recovery_auth_change`. That login returns the token T and the export key E. For a folder vault, the user enters the master password at this point. The client derives the new Wrap Key W: for a server account, W = HKDF-SHA256(E, `betterm/wrap`, no salt); for a folder vault, W = Argon2id over the password with the kept salt and parameters. It wraps the new Vault Key under W as the new password wrap, and under the new Recovery Key as the new recovery wrap. For a server account it also derives the new RecoveryAuthKey from the new Recovery Key. The client then builds the header: `key_epoch` N+1, `header_revision` R + 1, the new password wrap, the new recovery wrap, and the header MAC under the new Vault Key. For a server account the write is `PUT /v1/vault/header` with the session, `Step-Up-Token: T`, `If-Match: "R"`, and the body `{"write_action": "recovery_auth_change", "header": <the new header>, "header_mac": ..., "recovery_auth_key": <the new RecoveryAuthKey>}`. The transaction stores the new verifier beside the header, the header and the MAC, and it marks T used. For a folder vault the write is the header file under the header fork rules. This write is the commit point, and it always comes last.
5. If the commit is stale or fails, restart from the current state. The device re-reads the current header and the current records, and it re-encrypts every live item under the new Vault Key from the current state. It uploads the new records and manifest, and it runs step 4 again. It does not reuse the records of the failed attempt. Step 4 runs a new step-up login, so the master password is entered again (ADR 0007, Header). If the current header still has `key_epoch` N, the retry keeps the new Vault Key and the code the user has confirmed. If the header has moved to another epoch, the attempt starts again at step 1, with a new key of the next epoch, a new code and a new confirmation. The orphans of the failed attempt stay (see Orphans).
6. After the commit, the device writes a new local unlock cache under the new Vault Key, using the password it entered at step 4. It zeroizes the old Vault Key and the password. Each other device applies the new header under the Header MAC checks. It deletes its local unlock cache, asks for the master password, unwraps, and verifies the MAC under the new Vault Key. Until that succeeds, the header is not applied and sync is PENDING (Key epoch rules).

Until a device sees the commit at step 4, it treats records and manifests with a `key_epoch` above its header's as PENDING, not as Integrity errors (Key epoch rules). It ignores epoch N+1 data until then. Records and manifests with a `key_epoch` below the header's are superseded history. They are kept, and the current header does not require them to be decrypted.

After the commit, the old recovery code no longer unwraps the current header. Records written before the commit stay in history, encrypted under the old key. Nothing removes them in v0.1.

Orphans. A rotation that does not commit leaves orphans: N+1 records and manifests that no header lists. Devices with the old header treat them as PENDING, so they are not used. They count against the quota. They are garbage-collected later under the quota rules (ADR 0007, Storage, quota and cursor; ARCHITECTURE section 14, question 10). Nothing removes them in v0.1, and no device removes epoch N history.

For a folder vault the same steps apply to files. The new header is a new versioned file, and a header fork is resolved as described under Header fork.

Help text. The rotation help text includes this sentence: "Creates a new recovery code and re-encrypts the vault. Old codes stop working." It also includes: copies of old ciphertext held by a backend or backup stay readable with the old key. This wording is used in DESIGN 5.15, this ADR and ARCHITECTURE 5.6.

### Rejected alternatives

- **Recovery Key sent to the server.** Rejected. The server must never see the Recovery Key. RecoveryAuthKey gives the server a proof it can check without the key.
- **Email-based reset.** Rejected. An email reset could replace the login credential, but it could not unwrap the Vault Key without the Recovery Key. The email account would gain login power without any data recovery. ADR 0002 already excludes it for v0.1.
- **Re-wrapping the recovery wrap at each password change.** Rejected. It needs the Recovery Key, which the device does not hold.
- **Argon2id on the recovery path.** Rejected. A 256-bit key does not need stretching.
- **Rotation by re-wrapping only.** Rejected. The Vault Key would stay the same, so every existing ciphertext would still decrypt with it. Rotation protects nothing unless the Vault Key changes and the records are re-encrypted.

### Consequences

- The honest limit, which THREAT_MODEL must state: rotation does not protect ciphertext already copied by a backend or backup from a holder of the old Vault Key. Rotation protects future writes and the current header. It does not protect history.
- Storage grows. Rotation adds a full copy of every live item to history. Nothing removes old records in v0.1 (no compaction; ADR 0007), so repeated rotations grow storage linearly. Rotation needs room for one more copy of every live item within the quota. The 1 MiB headroom of ADR 0007 may be used by any record of at most 4 KiB, including rotation copies of small items. The server cannot tell record types apart, so this is a fairness trade-off, not a security control. If the copy does not fit, rotation is refused with `QuotaExceeded` before the first write.
- The UI sentence "Creates a new recovery code and re-encrypts the vault. Old codes stop working." is kept as specified. It is accurate for unwrapping the current header and for future writes. The help text must also say that copies of old ciphertext stay readable with the old key (see Rotation).
- A password change is not a containment step. The Vault Key stays the same, so a holder of the Vault Key keeps access. Rotation is the containment step.
- The recovery code is as sensitive as the master password. Whoever holds the code and a copy of the header can read the vault (THREAT_MODEL section 7.7). Losing both the code and the password means losing the data (ADR 0002).
- The code crosses the Tauri bridge into the webview for display, and again for input at restore. JavaScript strings cannot be wiped. This is the same gap that ADR 0009 records for the master password, and THREAT_MODEL section 9 lists it as a known gap.
- A reset gives the holder of the code full password control and can lock out the owner. That is the same power as the password itself, and it follows from the design.
- The header MAC does not stop a malicious server from refusing or delaying writes. Rollback is caught only by each device's high-water mark of `header_revision`. A new device trusts the first header it sees (ADR 0005). The MAC covers `key_epoch` (Header counters), so a changed plaintext epoch is detected once a device unwraps the header and checks the MAC (Header MAC checks).
- The checksum catches typing errors locally. A random error passes it with probability about 1 in 16.7 million.
- The format rule above means a future header format can change without the Recovery Key. Only a code rotation re-wraps the recovery wrap.
- A rotation that does not commit leaves orphans (Rotation, Orphans).

### Open details

1. **Display and input.** Display the code in groups separated by a hyphen. Input is case-insensitive and ignores hyphens and spaces. A character outside the alphabet is reported as a typing error before any request is sent. Planned (M1).
2. **Confirmation at creation and at rotation.** The user re-enters two randomly chosen groups of the code before the vault is created. The same confirmation is required before a rotation commits (Rotation, step 2). Planned (M1).
3. **Byte encoding of the AAD and the header MAC.** Decided (ADR 0006), M1. `vault_id` is 16 random bytes. All integers are fixed-width and big-endian: `envelope_version` is u16; `key_epoch` and `header_format_version` are u32; record `revision`, manifest `sequence` and `header_revision` are u64. The labels are ASCII with no terminator. The header MAC input is the concatenation, in this order, of: `vault_id` as 16 bytes; `header_format_version` as u32 big-endian; `header_revision` as u64 big-endian; `key_epoch` as u32 big-endian; `kdf_id` as one byte (1 = Argon2id v1.3); `m` as u32 big-endian (KiB); `t` as u32 big-endian; `p` as u32 big-endian; `salt` as u32 big-endian length followed by the bytes; the password wrap as u32 big-endian length followed by the bytes; the recovery wrap as u32 big-endian length followed by the bytes. For a server account, `kdf_id` is 0, `m`, `t` and `p` are 0, and the salt is empty, because the header holds no KDF parameters (ADR 0005). The test vectors for this encoding are an M1 deliverable (Planned, M1).
4. **Reset route.** Decided (ADR 0006), M2: the reset is the route pair under Reset route. It is the one exception to the step-up rule of ADR 0005.
5. **Retry of a rotation.** Decided (ADR 0006): a retry restarts from the current state, re-encrypts every live item, and uploads new records. The orphans of the failed attempt stay, and they are garbage-collected later under the quota rules (Rotation, step 5; Orphans).
6. **Stale-key devices.** A device that was offline during rotation may hold unsynced edits made under the old key. Those records cannot be read under the new key. Planned (M1): after the device unlocks with the new key by password, it re-encrypts its unsynced edits as new revisions under epoch N+1. It keeps the old-key records in history and reports the event. M1 property tests cover this (ARCHITECTURE section 11).
7. **PENDING and superseded epochs.** Decided (ADR 0006): PENDING applies to a `key_epoch` above the header's only. A lower value is superseded history (Key epoch rules).
8. **Key epoch in the header MAC.** Decided (ADR 0006), M1. The header MAC covers `key_epoch`. It sits after `header_revision` in the encoding of item 3. A backend that changes the plaintext `key_epoch` of a header is detected when a device unwraps the header and checks the MAC (Header MAC checks). The high-water mark of `header_revision` is not needed for this case.
9. **Epoch collision on a folder vault.** Two rotations that start from epoch N can both write epoch N+1 with different Vault Keys. The header fork rule (Header fork) selects one header, and the other rotation's N+1 records then fail to decrypt under the selected header's key. Those records are orphans of the archived header. They are kept, excluded from heads, and listed in the sync log, and they are not reported as Integrity errors. M1 property tests cover two rotations that race. Planned (M1, folder vaults).
10. **Order of writer identifiers.** Decided (ADR 0006), M1. Writer identifiers are 16 bytes. They are compared as byte strings, starting from the first byte. The comparison uses the bytes, not the text of the file name.
