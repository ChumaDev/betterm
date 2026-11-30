# ADR 0005: Account authentication with OPAQUE

Superseded for v0.1 by ADR 0011, ruling 4B: there is no unlock cache in v0.1.

Status: Accepted by the maintainer, 2026-11-27. No external cryptographic review was done, by the maintainer's decision. Implementation gates: known-answer vectors for every primitive (M1), and no protocol code for sync until the model in models/protocol passes every invariant (open details 32 to 34 of ADR 0007).

## Context

ADR 0002 derives a login value from the master password (Argon2id, then HKDF with a label for authentication) and sends it to the server at every login. The server stores a salted hash of that value. The design has two weaknesses, both recorded as residual risks in THREAT_MODEL section 6, in the entry for a malicious or compromised sync server operator:

- The login value is password-equivalent for offline guessing. The server receives it at every login, so a malicious or compromised operator can test password guesses at Argon2id cost each, with no other data.
- A database-only leak is enough for offline guessing. The stored hash and the account's Argon2id salt are all an attacker needs. The password-wrapped Vault Key in the header has the same weakness, because its Wrap Key comes from the same derivation.

ARCHITECTURE section 14 (question 5) and the same THREAT_MODEL entry name an asymmetric password-authenticated key exchange (aPAKE) as the remedy and call for an evaluation. This ADR records the choice: OPAQUE, RFC 9807. It supersedes the login-value part of ADR 0002.

## Decision

### Terms

Each name below has one meaning in ADR 0005, ADR 0006 and ADR 0007.

- `header_revision` (u64) increases on every header write, including a password change. It is the If-Match value for conditional writes and the high-water mark for rollback checks (ADR 0007). The header MAC covers it (ADR 0006), so a backend cannot change the counter undetected.
- `header_format_version` (u32) is the header schema version. It changes only when the format changes. It is bound into the AAD of each wrap together with `vault_id` and the slot label. It is never used for conditional writes. ADR 0006 explains how the wraps use it.
- `key_epoch` (u32) is the epoch of the Vault Key that the header commits to. It changes only in a key rotation (ADR 0006), and the header MAC covers it (ADR 0006).

### Account login uses OPAQUE

Status: Decided (ADR 0005), M2.

- The protocol is OPAQUE as specified in RFC 9807, implemented with the `opaque-ke` crate at major version 4 (`opaque-ke = "4"`). Version 5 is pre-release and is not used.
- The ciphersuite is the RFC 9807 ristretto255 OPRF with SHA-512, the 3DH key exchange, SHA-512 as the hash, and Argon2id as the key stretching function (KSF). It is fixed in code. Its identifiers are listed under Open details. Its wrapper lives in `betterm-crypto` (see Crate placement).
- The server never supplies or changes the KSF parameters. They are compiled into the client and are one set for every client of a ciphersuite version. The per-platform defaults in ADR 0009 do not apply to the OPAQUE KSF. The export key depends on the KSF output, so a desktop and a phone that used different sets would derive different export keys for the same account, and one of them could not unwrap the header.
- The single KSF set is m = 64 MiB, t = 3, p = 2. It is a module constant in `betterm-crypto`, with a test that asserts it against this ADR and checks it with `validate_kdf_params` (CLAUDE.md rule 14). The constant and the test are Implemented (M0). Calling `validate_kdf_params` before the primitive runs is Planned (M2). The set is not yet confirmed (Open details 3).
- All OPAQUE messages travel over HTTPS only (ADR 0008).
- The login start (`POST /v1/sessions/start`) is the prelogin step that ADR 0008 refers to. It returns no KDF parameters, because the client has none to receive.
- For an identifier with no account, the server uses the fake-credential path that RFC 9807 describes for identifiers without a record. Known and unknown identifiers run the same server code and the same work, so status, headers, body shape and timing bucket match (ADR 0008).
- The client's final message is the first point at which the server learns that a password was wrong. Throttling counts failed final messages, keyed by client IP and identifier hash (ADR 0008). A start message is never counted as a failure. The step-up finish counts the same way (Step-up authentication).
- After a successful login or registration, the client holds the OPAQUE export key. It derives the Wrap Key with HKDF-SHA256, info `betterm/wrap`, and no salt. The export key is never sent, stored or logged, and it is zeroized after the derivation. Planned (M2).
- Per account, the server stores the OPAQUE registration record (masking key, envelope and client public key, as RFC 9807 defines them), the header, and the account's other data. It stores no value that can log in or unwrap the Vault Key.
- At login the client sends the OPRF-blinded password. The value comes from the password, but it reveals nothing about the password and cannot log in or unwrap anything.

### Step-up authentication for sensitive actions

Status: Decided (ADR 0005), M2.

**Actions.** A step-up token is issued for exactly one action, chosen from this fixed list: `password_change`, `header_write`, `recovery_auth_change` and `account_delete`. The token is also bound to one account.

**Routes that need a token.**

- `POST /v1/account/password/registration`, in both of its stages, checks `password_change`.
- `PUT /v1/vault/header` checks the action of the write. The request names that action in the field `write_action`. The server derives the action the write needs, and it refuses the request unless `write_action` equals the derived action and the token's action equals `write_action`. A request that carries both a new RecoveryAuthKey and a new registration is refused with `400 invalid_write`. The derived action is:
  - `recovery_auth_change`, when the request carries a new RecoveryAuthKey in the field `recovery_auth_key`. That is the commit of a rotation (ADR 0006). A rotation needs no `password_change` token, because re-wrapping the password wrap is not a password change.
  - `password_change`, when the request carries a new password wrap from a staged registration. That is the commit of a password change, and of a format migration on a server account (ADR 0006, Wraps and their AAD).
  - `header_write`, for any other header write. No flow in this ADR produces one on a server account. The action keeps the rule that every header write needs a token.
- `DELETE /v1/account` checks `account_delete`.

**Routes that need no token.** `POST /v1/account/recovery` is authenticated by RecoveryAuthKey in the body (ADR 0006). The two reset routes are authenticated by RecoveryAuthKey (see Exception below).

**Issuing a token.**

- `POST /v1/account/step-up/start` takes the account identifier, the `action` and the OPAQUE credential request. It takes no session. It returns the OPAQUE credential response and a `state_id` (Open details 13).
- `POST /v1/account/step-up/finish` takes the identifier, the `action`, the `state_id` and the OPAQUE finalization message. On success it returns `step_up_token` and `expires_at`, and no session. The token is a random 256-bit value, valid for 5 minutes from the finish. The client also receives the export key from the same login, and that key is never sent to the server.
- An `action` outside the fixed list is refused with 400.

**Enforcement.**

- Every route that needs a token checks that the token's action equals the route's action. Any other case gets `403 reauth_required`: a missing, expired, used, wrong-action or wrong-account token. The response is the same for every cause (ADR 0008). The other codes for these routes are `412` for a stale `If-Match`, `409 registration_missing` for a missing or expired staged registration (the client then runs a new step-up and repeats the registration stages), and `400 invalid_write` for a contradictory header write.
- A token issued for one action cannot authorize another action.
- The client sends the token in the request header `Step-Up-Token`, never in a URL. The server stores only the SHA-256 hash of the token, as it does for session tokens.
- Within its validity, several requests of the token's action may use it. Only the commit of that action consumes it, in the same transaction as the action. The commits are the header commit of a password change, of a rotation and of any other header write, and the account deletion. The server marks the token used in that transaction and rejects it afterwards, including within the 5 minutes. Requests that are not the commit, such as the registration stages, do not consume it. A request that fails before the transaction commits, for example with `PreconditionFailed (412)`, does not consume it.
- The client runs the step-up login immediately before each header commit request, except a password change. A password change runs it first, because its registration stages need the token (Password change). A retry of a rejected commit runs a new step-up login (ADR 0007, ADR 0008).
- A step-up login is a login for throttling. A wrong password fails its final message and counts under ADR 0008.
- A stolen session token alone cannot perform these actions, because a step-up token needs the password.
- A password change and an account deletion revoke every session of the account and every outstanding step-up token of the account.
- Folder vaults have no server, so no step-up applies to them.

**Exception.** `POST /v1/account/recovery/reset/registration` and `POST /v1/account/recovery/reset` are authenticated by RecoveryAuthKey, take no step-up token, change the password slot and the OPAQUE registration, and revoke all sessions. This is the one exception to the step-up rule. A user who lost the password cannot complete an OPAQUE login, which is the reason for it (ADR 0006, Reset route).

### Sessions

Status: Decided (ADR 0005), M2.

- After login the server issues a random 256-bit bearer token. It stores the SHA-256 hash of the token, never the token.
- The idle lifetime is 7 days and the absolute lifetime is 30 days. An authenticated request refreshes the idle timer, but never past the absolute limit.
- An authenticated revoke-all endpoint ends every session of the account.
- Every session of the account is revoked on password change and on account deletion, and so is every outstanding step-up token of the account (Step-up authentication).

### Account lifecycle

- **Creation.** Status: Decided (ADR 0005), M2. The client runs OPAQUE registration, generates the Vault Key, builds the header (ADR 0006) and sends registration and header in one request. On the hosted instance the account is usable only after email verification. The verification token is sent in a POST body, never in a query string (ADR 0008). Open registration requires outgoing email; the server refuses to start in open mode without it (ADR 0008). The response is identical whether or not the identifier is taken, and a taken identifier never overwrites an existing record (ADR 0008).

- **Password change.** Status: Decided (ADR 0005), M2. The client is signed in and holds the unlocked Vault Key. The steps run in this order. Each step names its inputs.

  1. **Read the header.** `GET /v1/vault/header` with the session returns the header (`vault_id`, `header_format_version`, `header_revision`, `key_epoch`, the password wrap, the recovery wrap and the header MAC) and the ETag `"<header_revision>"`. Keep that revision as R.
  2. **Prove the current password.** Run a step-up login for action `password_change` with the current password: `POST /v1/account/step-up/start`, then `POST /v1/account/step-up/finish`. The client receives the token T and the export key E_old. This step runs first, because E_old opens the current password wrap in step 3.
  3. **Check the held key.** Derive W_old = HKDF-SHA256(E_old, `betterm/wrap`, no salt), and unwrap the current password wrap with it. The result must equal the held Vault Key, and the header MAC must verify under that key (ADR 0006, Header MAC checks). If either check fails, the change stops, and the device follows the key epoch rules of ADR 0006.
  4. **Evaluate.** `POST /v1/account/password/registration`, with the session and the header `Step-Up-Token: T`, and the body `{"stage": "evaluate", "registration_request": ...}`. The registration request is the OPAQUE registration request for the new password. The response is `{"staging_id": ..., "registration_response": ...}`. The server stores a staged registration under `staging_id`, bound to the hash of T. The server does not change the active registration.
  5. **Finish locally.** Finish the OPAQUE registration with the new password and the registration response. This yields the registration upload and the new export key E_new. Derive W_new = HKDF-SHA256(E_new, `betterm/wrap`, no salt), and zeroize E_new. Wrap the Vault Key under W_new with AAD `vault_id || "password" || header_format_version`. Build the new header with the same `vault_id`, `header_format_version`, `key_epoch` and recovery wrap bytes, the new password wrap, and `header_revision` R + 1. Compute its header MAC under the Vault Key (ADR 0006, Open details 3).
  6. **Upload the registration.** `POST /v1/account/password/registration`, with the session and `Step-Up-Token: T`, and the body `{"stage": "upload", "staging_id": ..., "registration_upload": ...}`. The response is 204. The upload is staged and does not yet replace the active registration.
  7. **Commit.** `PUT /v1/vault/header`, with the session, `Step-Up-Token: T`, `If-Match: "R"`, and the body `{"write_action": "password_change", "staging_id": ..., "header": <the new header>, "header_mac": ...}`. In one transaction the server checks the token and `If-Match`, replaces the OPAQUE registration with the staged upload, replaces the password wrap and the header MAC, stores the header as sent, whose `header_revision` is R + 1 (ADR 0011, D9), marks T used, deletes the staged registration, revokes every session and every outstanding step-up token, and creates a new session. It returns 200 with the new session. The server refuses the request with `409 registration_missing` if the staged registration is missing, expired or bound to another token, and with `400 invalid_write` if `key_epoch` or the recovery wrap differs from the stored one. The revision is not checked (ADR 0011, D9).

  On `PreconditionFailed (412)`, the staged registration and T are discarded, and the change starts again at step 1. On `403 reauth_required` or `409 registration_missing`, it starts again at step 2 with a fresh step-up. T is valid for 5 minutes from step 2, so a longer pause between steps 2 and 7 also starts again at step 2.

  The recovery wrap is not touched, so recovery wraps survive password changes (ADR 0006). After the commit the client keeps the new session. It deletes its local unlock cache, and it writes a new cache at the next unlock (Local unlock cache).

- **Folder vaults** follow the same rules without OPAQUE. The KDF salt and the Argon2id parameters are kept, and only the Wrap Key changes, because the password changed: the new Wrap Key is Argon2id over the new password with the kept salt and parameters. The new header has `header_revision` increased by one and a new MAC. It is written under the header fork rules of ADR 0006 (Header fork). No step-up applies, because no server is involved. Status: Planned (M1).

- **Deletion.** Status: Decided (ADR 0005), M2. Deletion requires a session and a step-up token for action `account_delete`, from a step-up login finish within the last 5 minutes. The client runs that login immediately before `DELETE /v1/account`. The server returns 204, deletes the data and revokes every session.

### Folder-only vaults (no server)

Status: Planned (M1).

- The Wrap Key is Argon2id(password, the salt in the header, the parameters in the header). No OPAQUE step is involved and no export key exists.
- `validate_kdf_params` checks the header's parameters against the floor and ceiling of ADR 0009 before any memory is allocated. A value outside the range is rejected.
- The parameters are pinned on the device after the first unlock that verifies, that is, after the Wrap Key unwraps the header and the header MAC verifies. A later header with different parameters is a hard error. The user can accept the new parameters only by explicit confirmation.
- A new device trusts the first header it sees and pins its parameters. This is trust on first use, the same model as the SSH host key. The floor bounds the damage.

### Local unlock cache

Status: Decided (ADR 0005), M1 for the desktop.

- Local Unlock Key = Argon2id(password, device salt, local parameters). The local parameters are chosen per device within the floor and ceiling of ADR 0009. They are never synced.
- The device salt is random and generated once per device. It is at least 16 bytes long; 32 bytes is proposed. It lives in the OS keychain and is never sent to any server.
- The Vault Key is cached wrapped under the Local Unlock Key, in a file in the app data directory (Open details 7). It is not the keychain that holds the Vault Key. Lock wipes the plaintext Vault Key and every derived key from memory. Planned (M1).
- The master password is always required to unlock. The cache only removes the server round trip for a server account; it never removes the password. Where no keychain is available, the cache is disabled (ARCHITECTURE section 14, question 18).
- A device whose cached Vault Key has a lower `key_epoch` than the header's deletes its local unlock cache when it sees the new epoch, before it checks the new header. Its next unlock then needs the master password and, for a server account, a server login to fetch the new wraps. The header MAC rules of ADR 0006 (Header MAC checks) apply to that unlock. A folder vault reads the new header file instead.

### Crate placement

Status: Decided (ADR 0005), M2, unless marked otherwise.

- The OPAQUE ciphersuite wrapper and the Argon2id KSF constants live in `betterm-crypto`, as module constants. The constants already exist and are Implemented (M0). The ciphersuite wrapper is Planned (M2). This supersedes ADR 0009 open detail 2, which placed them in `betterm-sync`.
- `betterm-sync` carries OPAQUE messages and envelopes as opaque bytes. It has no internal dependency and performs no cryptography, so it holds neither the ciphersuite nor the constants (ADR 0001).
- The client protocol steps run in `betterm-core`. It holds the export key in a zeroizing type and derives the Wrap Key with `betterm-crypto`.
- `betterm-server` runs the OPAQUE server side with the ciphersuite type from `betterm-crypto`. It never runs the KSF. It depends on `betterm-sync`, `betterm-crypto` and `betterm-secret` (ADR 0001). It must not depend on `betterm-vault`.
- The former login key type and its label do not appear in any crate or document. A CI check that keeps them absent is Planned (M0).

### Rejected alternatives

- **Login value derived from the password and sent to the server (ADR 0002 as first written).** Rejected. The value is password-equivalent for offline guessing and reaches the server at every login. Any copy of it, in a log, a proxy or a compromised server, is an offline oracle. The server must never receive a password-derived value that can log in or unwrap the vault.
- **SRP-6a (RFC 5054).** Rejected. The server stores a verifier derived from the password. A leaked verifier allows offline guessing at Argon2id cost per guess, with no further access to the server. An OPAQUE server record cannot be tested without the server's OPRF key. SRP also gives the client only a per-login session key, so the Wrap Key for the header would still come from a local password derivation that a header leak exposes to offline guessing. SRP leaves more protocol parameters to choose and validate than OPAQUE's single ciphersuite.
- **Plain Argon2id hash on the server.** Rejected. The server either receives the password, or receives a value derived from it and hashes that again. The second form is the ADR 0002 login value with one more step. The value sent at login stays password-equivalent for the server, and a database leak allows offline guessing at the same cost. This violates the rule that the server never receives a password-equivalent value, which is an invariant of THREAT_MODEL section 8.

### Consequences

What the server learns: identifiers, the registration record, blinded values at each login, the header ciphertext and its MAC, token hashes, client IP addresses, timing and login outcomes. It does not learn the password, the export key, the Wrap Key, the Vault Key, the Recovery Key or any item content.

What OPAQUE does not remove. An operator who holds the server's OPRF seed and a stored envelope or header can test password guesses offline. Each guess costs one OPRF evaluation and one Argon2id run at the fixed parameters. A database-only leak does not allow this, because the seed is not in the database. That is a real improvement over ADR 0002, where a database leak alone was enough. It does not stop the operator. THREAT_MODEL section 6 states this residual risk for the server operator.

The OPAQUE setup (the OPRF seed and the server key pair) is a root secret. Losing it locks out every account on that server. Leaking it enables the offline guessing above for every account. Operators keep it outside the database where they can, and the Docker image must not contain it.

Step-up authentication limits what a stolen session token can do. It cannot write the header, so it cannot change the password, the recovery code or the Vault Key, and it cannot delete the account. The reset routes need RecoveryAuthKey, which a session does not give. A stolen session token can still perform the sync actions its session allows, and ADR 0007 bounds those.

Cost: every login runs Argon2id at the fixed set. Every unlock with the local cache runs Argon2id at the local parameters. The M3 phone check covers both.

Parameter changes are protocol version changes. Clients of the old version keep working with old accounts. A client of the new version can migrate an account after a successful login with the old set: it has the password it just typed, so it can register under the new set and rewrap the header in the password-change flow. The server stores each account's ciphersuite version. Old clients stay supported until no account uses their version.

Milestones: OPAQUE ships with the server in M2 (Planned, M2). Folder vaults need no OPAQUE and ship in M1 (Planned, M1).

The rules of this ADR are stated in ARCHITECTURE section 8 and THREAT_MODEL section 7.10. ARCHITECTURE sections 5.5 and 6 describe the same rules (CLAUDE.md rule 6).

### Open details

1. **Protocol identifiers.** Confirm the ciphersuite identifiers and type names in `opaque-ke` 4 against RFC 9807 before the first build. Bind a version label into the OPAQUE context; the proposed label is `betterm/opaque/v1`. The server identity is a fixed label, proposed `betterm`, not a host name, so changing the host name does not break logins. Planned (M2).
2. **Server key pinning.** The client takes the server's OPAQUE public key from the first response over TLS and pins it to the account. A later change is a hard error that needs explicit confirmation, the same policy as the SSH host key. Planned (M2).
3. **KSF parameter set.** The set is m = 64 MiB, t = 3, p = 2: the RFC 9106 second recommended profile shape (m = 64 MiB, t = 3, p = 4) with p lowered for mobile, so that a phone can run it. The set is single; no per-platform choice exists. Status: Planned (M2). The set must be confirmed before M2 ships. The M3 phone check must pass before v0.3. The phone check comes after M2, so it is not a condition of M2, and a change it forces is a migration.
4. **Location of the KSF constants.** Decided (ADR 0005): the ciphersuite wrapper and the KSF constants live in `betterm-crypto` (Crate placement). The constants are Implemented (M0), and the ciphersuite wrapper is Planned (M2). This supersedes ADR 0009 open detail 2. `betterm-server` may depend on `betterm-crypto`, because it uses the ciphersuite type there and never runs the KSF.
5. **Route shapes.** Decided (ADR 0005), M2. The routes are:
   - `POST /v1/sessions/start` and `POST /v1/sessions/finish` for login, which return a session.
   - `POST /v1/accounts/start`, `POST /v1/accounts/finish` and `POST /v1/accounts/verify` for registration.
   - `POST /v1/account/step-up/start` and `POST /v1/account/step-up/finish`, which run the same OPAQUE login and return a step-up token instead of a session.
   - `POST /v1/account/password/registration`, with the stages `evaluate` and `upload`, for the password change (Password change).
   - `PUT /v1/vault/header` for header writes, including the password change commit and the rotation commit (ADR 0006).
   - `POST /v1/account/recovery` for the recovery endpoint, and `POST /v1/account/recovery/reset/registration` and `POST /v1/account/recovery/reset` for the recovery reset (ADR 0006).
   - `GET /v1/vault/header` for reading the header.
   - `DELETE /v1/account` for deletion.

   No route of its own changes the RecoveryAuthKey verifier. It changes only in a rotation commit (ADR 0006, Recovery authentication). ARCHITECTURE section 8 records the same routes.
6. **Password wrap AAD.** Decided (ADR 0006), M1: `vault_id || "password" || header_format_version`. The byte encoding is fixed by ADR 0006 open detail 3.
7. **Local cache AAD and storage.** Decided (ADR 0006), M1: the cache wrap uses AAD `vault_id || "local" || header_format_version`, with the encoding of ADR 0006. The wrapped blob is a file in the app data directory, next to the vault metadata, and it is never synced. It is deleted on password change and when the device sees a new key epoch (Local unlock cache), and it is rewritten on the next unlock.
8. **Folder vault connected to a server.** A folder vault derives its Wrap Key from Argon2id directly, and a server account derives it from the export key. Connecting a folder vault to a server account re-wraps its header under the server path after an unlock. The procedure is set in M2. Writing a password wrap on a server account always runs the password change flow of this ADR, with its staged registration. Planned (M2).
9. **Library review.** Before a crate uses `opaque-ke`, check its maintenance status and audit history (CLAUDE.md rule 8). Check whether its intermediate values (the OPRF output, the randomized password and the export key) are zeroized. Any gap goes into the known gaps of THREAT_MODEL section 9. Planned (M2).
10. **Test vectors.** Use the RFC 9807 test vectors where the RFC provides them. The HKDF step from export key to Wrap Key, and the local cache wrap, get Betterm vectors with the M1 key-hierarchy vectors. The OPAQUE vectors land in M2.
11. **argon2 version.** Implemented (M0). `opaque-ke` 4.0.1 is the newest 4.x release (checked 2026-11-26; 5.0.0-pre.0 is not used). With its `argon2` feature enabled, `cargo tree -i argon2` in a scratch project that pins `opaque-ke = "=4.0.1"` shows that opaque-ke 4.0.1 depends on argon2 v0.5.3. The workspace pins `argon2 = "0.5.3"` in `Cargo.toml`, which matches opaque-ke 4 through its argon2 feature, so one argon2 version serves both folder vaults and OPAQUE.
12. **Step-up token.** Decided (ADR 0005), M2: the token's form, lifetime, binding, use and storage are set under Step-up authentication for sensitive actions.
13. **Pending login state.** Decided (ADR 0005), M2: the `state_id` returned by the step-up login start is a random 128-bit value. The server keeps the pending OPAQUE state under it for 2 minutes. A finish with an unknown, expired or already used `state_id` is refused with `401 login_failed`. The same 2-minute rule applies to the login start of `POST /v1/sessions/start`.
14. **Staged registration.** Decided (ADR 0005), M2: an evaluate stage creates a staged registration under a new `staging_id`. It is kept for at most 5 minutes, and for a password change never beyond the expiry of its step-up token. The commit that activates it deletes it, and so does expiry. An account may hold several staged registrations at once. A commit activates only the one it names, and only when that one is bound to its token. The reset route uses the same rule, without a token binding.
