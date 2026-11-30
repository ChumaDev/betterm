# Betterm architecture

Last revised 2026-11-27. This document covers Betterm through milestone M4. It applies the ADRs in docs/adr. Where an open detail of an ADR conflicts with that ADR's decision text, the decision text wins, and section 14.2 records the resolution. Section 14.1 lists what is still open. Question numbers are kept from earlier revisions because other documents cite them.

Every control carries one status label:

- **Implemented (Mx):** in the repository and tested at milestone Mx.
- **Implemented (M1, local vault):** in the repository and tested for the M1 local vault file: no sync, no server, no keychain.
- **Decided (ADR n, Mx):** accepted, not yet built, delivered in Mx.
- **Planned (Mx):** scheduled work with no accepted decision. **Proposed:** a value not yet confirmed; it is not a control.

Behavior is written as a requirement ("must") or as a procedure in imperative form. Only controls labelled Implemented, Implemented (SSH slice) or Implemented (M1, local vault) exist in the repository. **Implemented (SSH slice)** labels the SSH vertical slice: betterm-ssh, betterm-core, the Tauri shell and the UI shell. The slice is part of M0 scope for the desktop shell. It kept hosts, known host keys and secrets in memory only. The M1 local vault replaced that store for hosts and known host keys. Sync, the keychain and any persistence of the unlock cache are not built.

## 1. Overview

Betterm is a self-hostable SSH client for desktop and mobile. The design keeps hosts, identities, keys, known host keys, snippets, port forwards, and settings in an encrypted vault. The vault is designed to sync through a backend the user chooses: a shared folder, S3-compatible storage, or the Betterm server. Items are encrypted on the device before they leave it. A backend holds ciphertext and the plaintext envelope fields of section 7.1. It must not be able to read item content, item types, item identifiers, passwords, or keys. Status: the local vault file is Implemented (M1, local vault), for hosts, groups, SSH keys and known host keys. Sync and the server are Decided (ADR 0002, 0005, 0007), M1 and M2.

Five rules shape the design:

1. Protocol, cryptography, storage, and sync live in Rust crates. The UI calls one API surface, `betterm-core`, and holds no key material (Implemented (M1, local vault)). The webview still sends host passwords and key text to core over IPC when a host is saved (section 1, trust boundaries).
2. Secrets live in memory only, in zeroizing types. Plaintext secrets are never written to disk: the vault file holds ciphertext only (Implemented (M1, local vault); the slice's in-memory rule is Implemented, SSH slice).
3. Every SSH connection verifies the host key. A changed key is a hard block. There is no accept-anything mode (Implemented, SSH slice; the vault-backed store is Implemented (M1, local vault)).
4. Sync never discards an edit. Concurrent edits stay in immutable history as a fork, and the user chooses the resulting body (ADR 0007).
5. The server never receives the master password or a value derived from it that could log in or unwrap the vault (ADR 0005).

Trust boundaries. The Rust core is trusted while the vault is unlocked. The webview shows decrypted host views and receives the master password once, as a string (Q29; Implemented (M1, local vault)). It also sends host passwords and key text to core over IPC, and its JavaScript copies cannot be wiped (THREAT_MODEL section 9). The sync backend is untrusted for the confidentiality and integrity of item content and trusted only for availability. Devices detect rollback and omission only as far as their high-water marks and manifests allow (ADR 0007). The OPAQUE OPRF seed and server key pair are root secrets: an operator who holds them and a stored header can test password guesses offline (ADR 0005). The OS keychain will hold the device salt and the session token (Planned, M1 and M2).

## 2. Components

```mermaid
flowchart TB
  UI["apps/ui (React, TypeScript, xterm.js)<br/>in apps/desktop (Tauri 2)"] --> Core["betterm-core<br/>sessions, unlock, vault service, API"]
  Core --> Vault["betterm-vault<br/>item model, store, heads, forks"] --> Crypto["betterm-crypto<br/>KDF, AEAD, key types"]
  Core --> SSH["betterm-ssh<br/>russh wrapper"] --> Hosts["SSH servers"]
  Core --> SFTP["betterm-sftp<br/>SFTP over betterm-ssh"] --> SSH
  Core --> Keychain["OS keychain or keystore"]
  Vault --> Sync["betterm-sync<br/>wire types, SyncBackend, OPAQUE messages as bytes"]
  Core --> Sync
  Sync -- "HTTPS" --> Server["betterm-server<br/>axum, SQLite"]
  Sync --> Folder["Shared folder<br/>Syncthing, iCloud Drive, Dropbox, git"]
  Sync --> S3["S3-compatible storage"]
```

The diagram shows the planned runtime links. The SSH slice implements its UI, `betterm-core`, `betterm-ssh` and the link to SSH hosts (Implemented, SSH slice). Rust dependency rules are in section 4.

## 3. Repository layout

```text
Cargo.toml               workspace, members = crates/*; lints in the manifest (Implemented, M0)
crates/betterm-*         seven crates: ssh and core (Implemented, SSH slice, extended by the local vault); crypto and vault (Implemented (M1, local vault)); sftp, sync and server: section 4
crates/betterm-secret    secret types, no internal dependencies (Implemented, M0; section 4)
crates/*/i18n/<locale>/  Fluent message files for Rust code (Decided, ADR 0010, M1)
apps/desktop, apps/ui    Tauri shell with its IPC commands, and React UI shell (Implemented, SSH slice); create, unlock, restore and lock screens (Implemented (M1, local vault)); the known-hosts screen (Implemented (M1, local vault)); keychain and settings screens are Planned (M1)
scripts/                 check-dependency-rules.mjs (Implemented, M0); ssh-integration.sh (Implemented, SSH slice); generate-ui-messages.mjs (Decided, ADR 0010, M1; the UI's current generator is apps/ui/scripts/gen-messages.mjs, Implemented, SSH slice)
```

## 4. Crate responsibilities

Dependency rules (Decided, ADR 0001, section "Dependency rules", with the betterm-secret row added by ADR 0009). A crate's workspace dependencies are exactly the crates in its row below. The check fails on any other workspace dependency and on any missing one. It covers normal, build and dev dependencies, reads `cargo metadata --no-deps --locked`, and runs in CI. The script in the repository enforces the table of this section, including `betterm-secret` (Implemented, M0). It checks direct dependencies only; the transitive check for `betterm-server` is Planned, M1. Only app shells depend on `betterm-core`. The web frontend depends on no Rust crate. Implemented (M0) for a stub means the crate compiles and its primitive functions return `NotImplemented`; the constants, the key newtypes and the Argon2id parameter check are real (section 13 lists the M1 replacements).

- **betterm-secret** (no internal dependencies; external dependencies `zeroize` and `secrecy` only, of which M0 uses `zeroize`). Implemented (M0), ADR 0009. Exports `SecretString` and `SecretBytes`: zeroized on drop, `Debug` prints `[redacted]`, no `Display`, no `Serialize`, no `Clone` or `Copy`. It is the only crate that defines secret types. Other crates depend on it only where their row lists it (section 4).
- **betterm-crypto** (betterm-secret). Implemented (M0): the key newtypes `WrapKey`, `LocalUnlockKey`, `VaultKey`, `RecoveryKey`, `RecoveryAuthKey` and `ManifestKey`, with `[redacted]` `Debug`; the Argon2id limits and defaults as constants; the OPAQUE key-stretching set as the constant `OPAQUE_KSF_PROPOSED`, with its test (its values are Proposed, section 14.1, question 31); `validate_kdf_params`; the `argon2` pin at 0.5.3, the version that `opaque-ke` 4.0.1 uses through its `argon2` feature (ADR 0005, open detail 11; ADR 0009). Implemented (M1, local vault): Argon2id v0x13 with those limits, validated before any allocation (project rule 14); HKDF-SHA256 for `betterm/wrap` (used by the M2 server path), `betterm/recovery-auth`, `betterm/header` and `betterm/manifest`; XChaCha20-Poly1305 with caller-supplied AAD; HMAC-SHA256 for the header MAC (ADR 0008); Recovery Key generation and its 56-character Base32 code with a 3-byte checksum (ADR 0006). Known-answer tests: RFC 9106 section 5.3, RFC 5869 case 1 and draft-irtf-cfrg-xchacha-03 A.3.1. Planned (M1): Betterm vectors for the wraps, the AADs and the header encoding. Decided (ADR 0005), M2: the OPAQUE ciphersuite wrapper. Pure: no I/O beyond `getrandom`.
- **betterm-sync** (no internal dependencies). Implemented (M1, local vault): the record envelope of section 7.1, with no `item_id` or `item_type` field. The `SyncBackend` trait with the `conditional_writes` flag is declared; the folder backend implements the record operations (Implemented, M1, folder primitives), and its header operations (list, read, and create without replacing a file) (Implemented, M1; ADR 0011, D4 and D10). Its manifest operations are Implemented (M1, folder): every manifest file is listed and read, and a manifest is written without replacing a file, under the writer named in the file name (ADR 0007, Folder layout; ADR 0011, D8). The trait takes and returns the manifest bytes (ADR 0011, D4). Implemented (M1, folder primitives): `FolderLayout` with the four folders; the file-name grammar, with `WriterId` and the record, header and manifest names, where a name that is not canonical parses to `None`; and a no-replace create that writes a temporary name in the same folder and then hard-links it to the final name, which fails when the name exists. Files are created with mode 0600 on Unix. File names come from typed values, so no name can leave the folder, and a symbolic link is never read as a record. On Unix the folder is synced after the link. A missing folder is `Unavailable`, never an absent file or an empty list. The hard link is the implementer's choice for open question Q6 and is not yet decided by the maintainer. Implemented (M1, folder backend): the record operations of `SyncBackend` apply the accept rule of ADR 0007 (lines 69 to 73) to the bytes of a record: a new record is created, an identical repeat is `Identical`, and a different one is `Integrity` with nothing overwritten. The vault encodes the bytes, and the backend never sees a record's fields (ADR 0011, D1 and D4). The model gate of ADR 0007 line 3 is met at the default bounds (ADR 0011, D5); the two-edit run is not complete. Planned (M1): the manifest operations of the folder backend (ADR 0011, D8); the header operations are listed above. Decided (ADR 0007), M1: the manifest and header as bytes with their plain fields, the cursor, `SyncError`, deterministic CBOR for canonical bodies, and the folder backend. OPAQUE messages are opaque bytes here; this crate performs no cryptography and holds no ciphersuite or constants (ADR 0005). Decided (ADR 0005), M2: the HTTP client.
- **betterm-vault** (betterm-crypto, betterm-sync, betterm-secret). Implemented (M1, local vault): `ItemType` with its one-byte encoding; the payload model of section 7.2 for Group, Host, KnownHost and SshKey, which are encoded and sealed (Identity, Setting, Snippet and PortForward are modelled, and the codec returns `NotImplemented` for them); record sealing and opening; the checks of section 7.2 that the local file runs; the single local file with its header, header MAC and records; create, open, restore and lock. A write appends a record, and removal appends a tombstone. Fork state is Implemented (M1, local vault): the index keeps every head of an item and marks a fork, and `heads` in `merge.rs` finds them. A fork whose bodies differ stays open, and reads and writes of its item fail with `Fork`. An identical-body fork is settled on open with one resolution record. Decided (ADR 0002, 0006, 0007), M1: the user's choice of a body for a fork with different bodies, the outbox, digests, high-water marks, quarantine, manifests and key rotation. No network I/O. Merge logic has property tests (`merge/tests.rs`, and the fork-shape test in `vault/tests.rs`).
- **betterm-ssh** (betterm-secret). Implemented (SSH slice, on russh 0.65.4): connection with timeout; the `HostKeyVerifier` trait, called in the handshake before authentication, so that this crate has no vault dependency; password, private key and agent authentication, tried in the order given (tested with Ed25519 keys and the fixture agent; on Windows the agent is not wired yet, Planned M1); PTY shell with resize and close; a byte stream as events and commands, with one owning task per connection; private key bytes as `SecretBytes`; russh types do not leave the crate. Not in the slice: RSA keys (the russh `rsa` feature is off), keyboard-interactive authentication, port forwarding. Decided (ADR 0001, 0009), M1: the public-key types the vault stores (RSA has no decision). Port forwarding is M2. **betterm-sftp** (betterm-ssh, betterm-secret). Decided (ADR 0001), M1: SFTP channels on an existing connection, transfers with progress, cancellation, resume and a temporary upload name. The code has a basic client (home, list, download to a `.betterm-part` file, upload, mkdir, remove, rename, close; 100 MiB per file); its status label is open (section 14.1, question 40). Manages neither connections nor credentials.
- **betterm-core** (every internal crate above). Folder header sync (`Betterm::folder_header_sync`) is Implemented (M1): it stores the open vault's header in the folder, verifies every header the folder holds, and selects among the verified headers, without applying any of them (ADR 0011, D3 and D4). The sync cycle that runs it on a timer is Planned (M1). Folder record sync (`Betterm::folder_record_sync`) is Implemented (M1): it stores the open vault's records in the folder and accepts the folder's records that this vault does not hold. A record whose parent has not arrived waits for the next pass, and a record that does not verify is refused and not applied (ADR 0007, accept rule; THREAT_MODEL I49). The folder timer, `FolderSyncTimer` (Implemented, M1, core; ADR 0011, D12), runs one pass and then waits: the proposed retry rule of ADR 0007, item 21, for an unreachable folder, and the idle interval otherwise. A trigger ends a wait, and triggers coalesce. The desktop shell does not start the timer yet, and no folder setting exists, so the timer runs in no product path (Planned, M1). `Betterm::folder_manifest_sync` is Implemented (M1): it reads every manifest in the folder, reports the listed heads that the vault lacks, and writes one manifest when the newest one does not list this vault's heads (ADR 0007, Manifest; ADR 0011, D8). `Betterm::folder_sync_pass` runs the header, record and manifest passes in that order. The 24-hour rule for a missing head is Planned (M1). Implemented (SSH slice): the only API the UI calls, whose methods are the IPC commands; sessions in memory; the `HostKeyVerifier` implementation, which stores a key only after the user confirms its fingerprint; event fan-out; mapping of crate errors to UI codes. Implemented (M1, local vault): create, unlock, lock and restore of the vault; hosts, groups, SSH key logins and known host keys read from and written to the vault, with the host-key check against it; a key login loads its `SshKey` record for one login only; a stored agent login connects through the SSH agent on Unix (Implemented, M1); the list, the reset and the removal of known host keys (Implemented, M1, local vault): a reset archives the current key, and the next connection to that host asks for its key again, while the archived key stays as history (DESIGN 5.13). Decided (ADR 0001, 0005), M1: the tokio runtime handle, the unlock state machine beyond the password (5.1), the sync scheduler, and the unlock-cache trait (desktop keyring). Decided (ADR 0005), M2: the OPAQUE client steps, holding the export key in a zeroizing type. External: `keyring` (desktop feature), `opaque-ke` 4 (M2).
- **betterm-server** (betterm-sync, betterm-crypto, betterm-secret). It must not reach betterm-vault, betterm-ssh, betterm-sftp or betterm-core by any path. Decided (ADR 0005 to 0008), M2: the API of section 8; accounts; the OPAQUE server side, which uses the ciphersuite type from betterm-crypto and never runs the key-stretching function; sessions and step-up tokens; headers, manifests and records; quotas; rate limits; SQLite through sqlx; a library with a binary wrapper and a Docker image. It decrypts nothing. External: `opaque-ke` 4, `sha2`, `hmac` (ADR 0008, dependency section), `getrandom`. Implemented (M0): `GET /v1/health` is the only route.
- **apps/desktop** (betterm-core only) and **apps/ui**. Implemented (SSH slice): the Tauri commands and the session-event forwarder; the UI shell with host search and list, terminal tabs, the terminal, the status bar, the host-key, add-host, host-picker, quick-connect and confirm dialogs, and the command palette. Implemented (M1, local vault): the create, unlock, restore and lock screens and the vault commands behind them. The known-hosts screen is Implemented (M1, local vault): the table, the reset and the remove (DESIGN 5.13). Keychain and settings are Planned (M1) screens. Host and group editing, the OpenSSH config import and the basic SFTP panel are in the code; their labels are open (section 14.1, question 40). Decided (ADR 0001, 0010), M1: Tauri platform adapters, identities and keys in the UI, the SFTP browser, sync status, fork review and locale override. The shell holds no key material and persists no decrypted data (Decided, M1; section 1 notes the exceptions).

## 5. Data flows

### 5.1 Unlock and lock

Common (Decided, ADR 0005, 0009; folder M1, server M2):
1. The UI passes the master password to betterm-core once and drops its reference. JavaScript cannot clear the string (Q29).
2. The master password is always required to unlock. In v0.1 there is no local unlock cache (ADR 0011, ruling 4B). The cache removes only the server round trip; it never removes the password. Otherwise the core runs the folder path or the server path below.
3. Lock zeroizes the Vault Key and the Wrap Key and drops the index (Implemented (M1, local vault)). The Local Unlock Key, the manifest key and any export key are not built (Decided, M1). In v0.1, locking the vault closes the open SSH and SFTP sessions first (ADR 0011, ruling 3A; DESIGN 5.3). A v0.2 setting may keep them open (Planned, M2; section 14.1, question 16). THREAT_MODEL A5 states the same rule.

Folder vault (M1). Steps 1, 3 and the unlock in step 4 are Implemented (M1, local vault) for the local file; the comparison in step 2 and the pin in step 4 are Decided (ADR 0009), M1:
1. Read `header_format_version`, the Argon2id parameters and the salt from the folder header.
2. Check the parameters against the ADR 0009 limits before any allocation, and compare them with the parameters pinned on this device. A difference is a hard error that the user may accept only by explicit confirmation.
3. Run Argon2id on the blocking pool to produce the Wrap Key. Open the password wrap with AAD `vault_id || "password" || header_format_version`. Any failure shows "could not unlock with this password". Then check the header MAC with the unwrapped Vault Key; a failure is an Integrity error and the header is not applied.
4. On the first verified unlock, pin the parameters in device-local state. Zeroize the Wrap Key and give the Vault Key to the vault service.

Server account (M2, ADR 0005):
1. Run the OPAQUE login (`POST /v1/sessions/start`, then `POST /v1/sessions/finish`). The client runs the key-stretching function with the set compiled into betterm-crypto; the server never runs it. A failed finish returns `401 login_failed`, identical for known and unknown identifiers.
2. Pin the server's OPAQUE public key at first contact; a later change is a hard error that needs explicit confirmation (ADR 0005, open detail 2).
3. Derive the Wrap Key with HKDF-SHA256 over the export key, info `betterm/wrap`, no salt. Zeroize the export key. Fetch the header (`GET /v1/vault/header`) and continue at folder steps 3 and 4.

Local unlock cache (not in v0.1; ADR 0005 planned it for M1 desktop and M3 Android, ADR 0011 ruling 4B):
1. Derive the Local Unlock Key with Argon2id over the password, a device salt (created once, at least 16 bytes and 32 proposed, kept in the OS keychain, never sent) and per-device parameters within the ADR 0009 limits. Local parameters are never synced.
2. Open the cached Vault Key with AAD `vault_id || "local" || header_format_version`. The cache file lives in the app data directory and is never synced. It allows unlock without network access; it does not replace the password. Biometric unlock is Q17. Without a keychain the cache is off (Q18). Delete it on password change, and rewrite it at the next unlock. A device deletes the cache when the header it reads has a higher `key_epoch` than its cached Vault Key, before it asks for the password (section 5.4, step 1). The next unlock then needs the master password and, for a server account, an OPAQUE login that fetches the new wraps (ADR 0005, Local unlock cache; ADR 0006, Header MAC checks).

### 5.2 Open an SSH session (Decided, ADR 0001; M1; the SSH slice implements these steps with in-memory stores, Implemented, SSH slice)

1. `open_session(host_id, tab_id, size)` reads the host, identity and key from the index and returns a session ID at once. The task connects over TCP with a timeout and completes the SSH handshake.
2. `HostKeyVerifier::verify` checks the known-host store. A matching record continues. No record emits a prompt with algorithm and fingerprint; trusting writes a known-host record, a vault write that marks the vault dirty. A different record is a hard block: the core emits both fingerprints and aborts, and reset removes the old record only after explicit action and a fresh prompt.
3. The identity's order is agent, public key, password (Decided, ADR 0001, 0009; M1). The SSH layer tries the methods it is given, in order (Implemented, SSH slice). The core passes one method, the stored login of the host, so a fallback across a host's methods is not built (Planned, M1). Secrets are `SecretString` or `SecretBytes` values, dropped after use. Open a session channel, request a PTY with size, and start the shell.
4. `Data(bytes)` events travel over a bounded channel; write, resize and close commands arrive over a second one. A per-session forwarder batches data and emits it to the webview. A full channel blocks the reader, and SSH flow control slows the remote side. On exit emit `Exited(status)`; on network failure emit `Disconnected(reason)`. Reconnect repeats steps 1 to 3 for the same host and reuses the tab.

### 5.3 SFTP transfer (Decided, ADR 0001; M1)

1. `sftp_open(session_id)` opens an SFTP subsystem on the existing connection. A lost connection is reopened from the host configuration, which needs an unlocked vault.
2. List, stat, rename and delete are request-response calls. Remote names stay bytes; invalid UTF-8 is shown with replacement characters.
3. `sftp_transfer` (Decided, M1; not built) would create a task with progress events at a bounded rate. Downloads write `<name>.betterm-part` and rename on success (built). Uploads write the remote name directly in the code; the temporary remote name is not built. Each chunk checks the cancellation token, and cancellation removes the temporary file (not built). Retry starts from zero; resume is Q19.

### 5.4 Sync cycle (Decided, ADR 0007; M1 folder, M2 server)

Triggers: application start, unlock, a timer, a manual request and a debounced local change. Runs for one vault never overlap.

1. **Header.** Read the header and compare its plaintext `key_epoch` with the epoch of the Vault Key the device holds. A device that holds no Vault Key treats the header as higher. A lower epoch is superseded and is not applied. An equal epoch is checked with the held key. A higher epoch: the device asks for the master password (a later version with an unlock cache also deletes it; ADR 0011, ruling 4B), unwraps the Vault Key with the password wrap (or the recovery wrap on the recovery path), and only then verifies the header MAC under that key. Until that succeeds, the header is not applied and sync is PENDING. A device never verifies a MAC with a key from an older epoch, and a MAC that fails after a successful unwrap is an Integrity error for the header. No header revision is read, and no high-water mark is kept (ADR 0011, D3; CLAUDE.md rule 12). A header names every leaf its writer saw when it committed, so one writer never has two leaves (rule C). A header is usable when it is visible and every header it names is usable along the whole chain; a header with a missing ancestor waits (PENDING). A leaf is a usable header that no usable header names. Among the leaves, the highest key epoch wins, and between leaves of that epoch the header whose writer identifier sorts higher wins. The writer identifier is a random 128-bit value that each device creates once and stores in its local state; it is part of the folder header file name. Identifiers are compared as their 16 bytes, first byte first. The other leaves at that epoch are archived under headers/archive/ with their own names, and the user is told which header was kept. A password does not choose the header: the selected header is opened with the password the user types. A lost password change or rotation is re-applied by hand. Status: Decided (ADR 0011, D3; the implementer decided it under the maintainer's delegation, and it departs from ruling 1B's wording). The selection function is Implemented (M1, betterm-sync, `header_select`). The header format of D10 is Implemented in the local file. The folder backend stores and lists headers (Implemented, M1). The header pass that writes them is Implemented (M1, folder; `Betterm::folder_header_sync`).
2. **Manifest.** Read every manifest the folder holds. A `key_epoch` above the header's is PENDING and is not decrypted; a lower one is superseded history. Otherwise open it and check that its body sequence equals the AAD sequence. No sequence is a rollback mark, and no manifest is refused for being low (ADR 0011, D8). Every head that a current-epoch manifest lists and the device does not hold is a missing reference, which is PENDING (section 7.2). The manifest pass then writes one manifest, at the highest sequence in the folder plus one, when the newest manifest does not list one of this device's heads (step 6; ADR 0011, D11).
3. **Pull and verify.** Server: `list_records` after the cursor, then `get_record` for new records. Folder: diff record names against the local set. Run the checks of section 7.2. A failure quarantines the record and excludes it from heads.
4. **Store and resolve.** Keep every verified record. Identical bytes for a known `record_id` are a no-op; different bytes are an Integrity error. For each touched item compute the heads (section 7.2). One head sets the state. Heads with identical canonical bodies get one automatic resolution record (parents = all heads). Heads with different bodies, including a tombstone beside a live body, are shown side by side; the user picks a body or a combined body, and one resolution record is written. For a deletion beside an edit the choices are Keep edited and Delete; v0.1 has no Restore action (Decided, ADR 0007, M1; DESIGN 5.14). A device applying a resolution fetches all its parents first. A head that the current manifest lists with a `key_epoch` other than the header's is PENDING under section 9.
5. **Push.** Upload each outbox record in its stored bytes. `Created` or `Identical` acknowledges it; other results follow section 9.
6. **Manifest.** The device writes one manifest, with the current `key_epoch` and sequence = the highest sequence in the folder plus one, when the newest manifest does not list one of its heads. This is ADR 0011, D11, which replaces the trigger of ADR 0007, line 179. The write comes after the records of the pass are stored (Implemented, M1 folder: `Betterm::folder_sync_pass` runs it last).
7. **Advance.** Mark acknowledged records synced, store the cursor, and emit a status event: last success, pending count, PENDING objects, open forks, quarantined records.

Each item's apply is one transaction, and every step is idempotent. A crash leaves a valid state: an open fork, a record waiting for parents, or a manifest one sequence behind (ADR 0007). A local edit becomes a record whose parents are the item's heads; its exact bytes enter the outbox before any upload.

### 5.5 Password change (Decided, ADR 0005, 0006; folder M1, server M2)

Server account (M2). The client is signed in and holds the unlocked Vault Key. The step-up login runs before any registration stage, because its export key opens the current password wrap. The steps run in this order (ADR 0005, Password change):
1. Read the header with `GET /v1/vault/header`. Keep its ETag revision as R.
2. Prove the current password. A step-up login for action `password_change` (`POST /v1/account/step-up/start`, then `POST /v1/account/step-up/finish`) returns the token T, valid for 5 minutes, and the export key E_old. E_old opens the current password wrap, and the unwrapped key must equal the held Vault Key and verify the header MAC (ADR 0006, Header MAC checks). Zeroize E_old.
3. Evaluate. `POST /v1/account/password/registration` with stage `evaluate`, the session and `Step-Up-Token: T`, and the OPAQUE request for the new password. The response gives a `staging_id`. The active registration does not change.
4. Finish locally with the new password. This yields the upload and the export key E_new. Derive W_new = HKDF-SHA256(E_new, `betterm/wrap`, no salt) and zeroize E_new. Wrap the Vault Key under W_new with AAD `vault_id || "password" || header_format_version`. Build the header with the same `key_epoch` and recovery wrap, the new password wrap and `header_revision` R + 1, and compute its MAC under the Vault Key.
5. Upload with stage `upload` (204). The registration is staged and not yet active.
6. Commit. `PUT /v1/vault/header` with the session, `Step-Up-Token: T`, `If-Match: "R"` and the body `{"write_action": "password_change", "staging_id": ..., "header": ..., "header_mac": ...}`. In one transaction the server checks the token and `If-Match`, activates the staged registration, replaces the password wrap and the header MAC, stores the header as sent, with `header_revision` R + 1 under the header MAC (ADR 0011, D9), consumes T, deletes the staged registration, revokes every session and outstanding step-up token, and creates a new session, which it returns with 200. It refuses with `409 registration_missing` a staged registration that is missing, expired or bound to another token, and with `400 invalid_write` a `key_epoch` or recovery wrap that differs from the stored one. The revision is not checked (ADR 0011, D9).

On `412`, the staged registration and T are discarded, and the change starts again at step 1. On `403 reauth_required` or `409 registration_missing`, it starts again at step 2 with a fresh step-up. After the commit the client keeps the new session, deletes its local unlock cache and writes a new one at the next unlock. The recovery wrap is not touched, so recovery wraps survive password changes (ADR 0006).

Folder vault (Planned, M1): the salt and the Argon2id parameters are kept, and only the Wrap Key changes, because the password changed. The new Wrap Key is Argon2id over the new password. The new header has the new password wrap, `header_revision` increased by one and a recomputed MAC, and it is written under the header fork rules of section 5.4. No step-up applies, because no server is involved. A password change is not a containment step; rotation is (ADR 0006).

### 5.6 Recovery, restore and rotation

Restore, server account (Planned, M2; the M2 exit test):
1. Check the code's checksum. Derive RecoveryAuthKey = HKDF-SHA256(Recovery Key, `betterm/recovery-auth`, no salt). `POST /v1/account/recovery` with the identifier and RecoveryAuthKey, without a session. The response carries the full header of section 7.4, so the MAC covers the password wrap too. Unwrap the Vault Key with the recovery wrap and check the header MAC (section 5.4, step 1; ADR 0006).
2. Reset the password. Run the reset registration: `POST /v1/account/recovery/reset/registration` with stage `evaluate`, RecoveryAuthKey and the OPAQUE request for the new password. Finish locally as in section 5.5, step 4, with the recovery wrap unchanged and `header_revision` R + 1, where R is the revision from the recovery response. Upload with stage `upload`. Then commit with `POST /v1/account/recovery/reset`, which takes RecoveryAuthKey, the `staging_id`, the header, its MAC and `If-Match: "R"`. Neither route takes a step-up token, because a user who lost the password cannot complete an OPAQUE login; this is the one exception to the step-up rule (section 8; ADR 0005, ADR 0006). The commit revokes all sessions and issues none. The device then creates its device salt and cache.

Restore, local vault file (Implemented (M1, local vault)): the user enters the code; the client checks the checksum, unwraps the Vault Key with the recovery wrap and checks the header MAC. The user then sets a new master password, and the client writes a new password wrap and a header with `header_revision` increased and the MAC recomputed. The code and the Vault Key do not change. Join of a folder vault on a clean profile, which needs no server (the M1 exit test), is Implemented (M1, core; `Betterm::join_folder_vault`): the recovery code opens the folder's headers, the device verifies the one it starts from and selects among them (ADR 0011, D3), and it writes its own successor header under its own writer, not the original writer, so two devices never leave two leaves of one writer. The device then pulls every record in a folder pass. The desktop shell has no join screen yet, and the writer identifier is passed in by the caller: its storage in local state is Planned (M1). The device's KDF pin on the first verified unlock is Decided (ADR 0009), M1.

Rotation (regenerates the code). Decided (ADR 0006, 0007); folder M1, server M2.

Preconditions: the device is unlocked. Every item has one head; the user resolves forks first. For a server account, the server is reachable. The quota has room for one more copy of every live item; if not, rotation is refused with `QuotaExceeded` before the first write.

Order. The header holds the current `key_epoch`, N. Rotation writes all new data under epoch N+1 first and commits the header last. The commit is one header write whose derived action is `recovery_auth_change`, because it carries a new RecoveryAuthKey. It needs no `password_change` token, because re-wrapping the password wrap is not a password change. On a server account the step-up login runs immediately before the commit, because its export key re-wraps the password slot.
1. Generate a new Vault Key (epoch N+1) and a new Recovery Key.
2. Show the new recovery code and require the user to confirm that it is stored. The rotation continues only after the confirmation, and before any upload.
3. Upload under N+1. For each item, write one record under N+1: body = current state (live or tombstone), parent = the item's single head, revision = head + 1, new random `record_id`. Then write one manifest under N+1 with the highest verified manifest sequence plus one and the new heads. On the server the write is conditional on the expected sequence; a concurrent update fails it with `PreconditionFailed`, and the rotation restarts from step 5. Folder backends cannot make this check, so before the commit the device lists the records again and restarts from step 5 if an item's epoch N heads have changed (ADR 0006; ADR 0007, open detail 19).
4. Commit. The device reads the current header and records its `header_revision` as R. If an item's epoch N heads have changed since step 3, it restarts from step 5. Otherwise it runs the step-up immediately before the commit request. For a server account the user enters the master password, and the client runs the step-up login for action `recovery_auth_change`, which returns the token T and the export key E. The client derives W = HKDF-SHA256(E, `betterm/wrap`, no salt) and wraps the new Vault Key under W as the password wrap. For a folder vault W is Argon2id over the password with the kept salt and parameters. The new recovery wrap is the Vault Key wrapped under the new Recovery Key. For a server account the client also derives the new RecoveryAuthKey from the new Recovery Key. The header has `key_epoch` N+1, `header_revision` R + 1, both wraps, and the header MAC under the new Vault Key. For a server account the write is `PUT /v1/vault/header` with the session, `Step-Up-Token: T`, `If-Match: "R"` and the body `{"write_action": "recovery_auth_change", "header": ..., "header_mac": ..., "recovery_auth_key": ...}`. In one transaction the server stores the new verifier with the header and consumes T. For a folder vault the write is a header file under the fork rules. This write is the commit point, and it always comes last.
5. If the commit is stale or fails, restart from the current state. The device re-reads the header and the records, re-encrypts every live item from the current state under the new Vault Key, uploads the new records and manifest (step 3), and retries the commit (step 4). It does not reuse the records of the failed attempt. Step 4 runs a new step-up login, so the master password is entered again. If the header still has `key_epoch` N, the retry keeps the new Vault Key and the code the user confirmed. If the header has moved to another epoch, the rotation starts again at step 1, with a new key, a new code and a new confirmation. The orphans of the failed attempt stay (see the orphans paragraph below).

After the commit, the device zeroizes the old Vault Key. Each other device applies the new header only after the master password unwraps the new key and the MAC verifies (section 5.4, step 1). No unlock cache is replaced or deleted in v0.1 (ADR 0011, ruling 4B). Before a device sees the commit (step 4), it treats N+1 records and manifests as PENDING and ignores them; they are not Integrity errors. After it sees the commit, epoch N objects are superseded history: they are kept and do not enter item state. A device that was offline during the rotation re-encrypts its unsynced edits as new N+1 revisions after it unlocks with the new key, and keeps the old records (ADR 0006, open detail 6; M1 property tests).

A rotation that does not commit leaves orphans: N+1 records and manifests that no header lists. Devices with the old header treat them as PENDING. Orphans are garbage-collected later under the quota rules, as part of compaction (Q10). v0.1 defines no delete request (ADR 0007, open detail 27), so until one exists they stay and count against the quota. Orphans of a lost race follow ADR 0006, open detail 9. No device removes epoch N history, and no device reclaims N+1 data it did not write (Planned, M1).

Records written before the commit stay in history under the old key, and nothing removes them in v0.1. Rotation protects future writes and the current header, not history (ADR 0006, Consequences). Help text (Decided, ADR 0006; DESIGN 5.15 uses the same wording): "Creates a new recovery code and re-encrypts the vault. Old codes stop working. Copies of old ciphertext held by a backend or backup stay readable with the old key."

## 6. Key hierarchy

Status: Implemented (M1, local vault) for the Argon2id limits and the desktop defaults, the Vault Key, the folder Wrap Key, the Recovery Key and the header MAC key; the rest is Decided (ADR 0002, 0005, 0006, 0009), M1 folder, M2 server. Argon2id limits (ADR 0009): floor m >= 64 MiB, t >= 3, p >= 1; ceiling m <= 1 GiB, t <= 10, p <= 16; defaults desktop m = 128 MiB, t = 3, p = 4, mobile m = 64 MiB, t = 3, p = 2. The defaults are tuned by benchmark in M1 (Planned, M1). The OPAQUE key-stretching set is one set for every client, is not per platform, and is not supplied by the server: m = 64 MiB, t = 3, p = 2. That is the shape of the RFC 9106 second recommended profile (t = 3, m = 64 MiB) with p lowered from 4 to 2 for phones. Status: Proposed (ADR 0005). It is held as the constant `OPAQUE_KSF_PROPOSED` in `betterm_crypto::constants`, with its test (Implemented, M0). It must be confirmed before M2 ships, and the M3 phone check must pass before v0.3 (Q31). The ADR 0009 defaults do not apply to it.

| Key or secret | Size | Derivation | Where it lives | Leaves the device |
|---|---|---|---|---|
| Master password | user input | typed | never stored | no |
| OPAQUE export key | OPAQUE output | login or registration | memory; zeroized after the Wrap Key step | no |
| Wrap Key | 32 bytes | server: HKDF-SHA256(export key, `betterm/wrap`, no salt); folder: Argon2id(password, header salt, header parameters) | memory until the password wrap opens | no |
| Local Unlock Key | 32 bytes | Argon2id(password, device salt, local parameters) | memory while unlocking | no |
| Vault Key | 32 bytes | random, one per `key_epoch`, at creation or rotation | memory while unlocked; elsewhere wrapped only | only wrapped |
| Recovery Key | 32 bytes | random, at creation or rotation; the code adds 3 checksum bytes and is Base32 without padding, 56 characters in groups of 4 | shown once; never stored | no |
| RecoveryAuthKey | 32 bytes | HKDF-SHA256(Recovery Key, `betterm/recovery-auth`, no salt) | client; the server keeps a salted SHA-256 | yes, over TLS |
| Header MAC key | 32 bytes | HKDF-SHA256(Vault Key, `betterm/header`, no salt) | memory while unlocked | no |
| Manifest key | 32 bytes | HKDF-SHA256(Vault Key, `betterm/manifest`, no salt) | memory while unlocked | no |
| Device salt | 32 random bytes (at least 16) | random, once per device | OS keychain | no |
| Session token | 256-bit random | server | client keychain; SHA-256 on the server | yes, as a bearer token |
| Step-up token | 256-bit random | server, from a step-up login finish | client memory for one action; SHA-256 on the server | yes, once, as a bearer token |

AAD and encodings (Implemented (M1, local vault) for the record and folder wrap AADs; Decided, ADR 0006, 0007; M1). Password wrap `vault_id || "password" || header_format_version`. Recovery wrap `vault_id || "recovery" || header_format_version`, with the version stored in that wrap. Local cache `vault_id || "local" || header_format_version`. Record `vault_id || key_epoch || envelope_version || record_id || revision`. Manifest `vault_id || key_epoch || "manifest" || sequence`. Identifiers are 16 bytes. Integers are fixed-width and big-endian: `envelope_version` is u16; `key_epoch` and `header_format_version` are u32; record `revision`, manifest `sequence` and `header_revision` are u64. Labels are ASCII with no terminator. Variable-length fields carry a u32 length prefix (ADR 0006, open detail 3).

Header MAC (Implemented (M1, local vault) for the local file, with the encoding below; Decided, ADR 0006, open details 3 and 8; ADR 0007, open detail 28), M1 folder, M2 server. The MAC is HMAC-SHA256 under the header MAC key of the table above. Its input is the concatenation, in this order, of: `vault_id` as 16 bytes; `header_format_version` as u32 big-endian (2); `header_id` as 16 bytes; `writer` as 16 bytes; `header_revision` as u64 big-endian; `key_epoch` as u32 big-endian; `attempt_id` as 16 bytes; the parent list as a u32 big-endian count and 16 bytes per parent; `kdf_id` as one byte (1 = Argon2id v1.3, 0 = no KDF); `m` as u32 big-endian (KiB); `t` as u32 big-endian; `p` as u32 big-endian; `salt` as u32 big-endian length followed by the bytes; the password wrap as u32 big-endian length followed by the bytes; the recovery wrap as u32 big-endian length followed by the bytes; and `record_count` as u32 big-endian, the number of records in the file (zero in a folder header file, which holds none; ADR 0011, D2). A server account uses `kdf_id` 0, `m`, `t` and `p` 0, and an empty salt. The server's RecoveryAuthKey verifier is not covered. Implemented (M1, local vault) for the input above (ADR 0011, D2 and D10). The folder header uses the same message, and its file name is `header-<header_id>`. A device checks the MAC only after it has unwrapped the Vault Key (section 5.4, step 1). Test vectors for this encoding and for each AAD are M1 exit items (section 11; Planned, M1).

## 7. Data model

### 7.1 Record envelope

Status: Implemented (M1, local vault) for the fields below in the local file; the sync backends are Decided (ADR 0007), M1. Plain fields, in storage order. `vault_id` is not stored per record; it is bound by the AAD.

| Field | Plain or encrypted | Bound by | Rule |
|---|---|---|---|
| record_id | plain | AAD; payload repeat | 16 random bytes, generated once per record, never derived from content |
| revision | plain | AAD; payload repeat | u64; 1 + the largest parent revision, or 1; informational, no rule reads it |
| parents | plain | payload repeat | sorted by bytes, no duplicates, never the record's own `record_id` |
| key_epoch | plain | AAD | u32; the epoch of the Vault Key that encrypts the record (section 5.6) |
| envelope_version | plain | AAD | u16; known values only; an unknown value is an Integrity error |
| nonce | plain | none | 24 random bytes |
| ciphertext | encrypted | AEAD tag | XChaCha20-Poly1305 under the Vault Key of `key_epoch`; the plaintext is the payload of section 7.2 |

The record AAD is `vault_id || key_epoch || envelope_version || record_id || revision`. It replaces the AAD of ADR 0002. Binding `record_id` and `revision` removes the relabel attack: a backend cannot give a record another identifier, revision, epoch or version without the AEAD check failing. `item_id` is inside the ciphertext, so a backend cannot move a record to another item. `parents` are outside the AAD and are checked against the repeat in the payload (section 7.2).

### 7.2 Payload and verification

Status: Implemented (M1, local vault) for steps 1, 3, 4 and 5 and the same-item part of step 6. The epoch rules of step 2 and the head and missing-reference rules below are Decided (ADR 0007), M1. Section 9 gives the client action for each failure.

The encrypted payload holds `item_id`, `item_type`, the repeats of `record_id`, `revision` and `parents`, and `body`: `Item` (section 7.3) or `Tombstone` (no fields). Each repeat must equal its envelope field after decryption. A deletion is a Tombstone whose parents are all current heads. Tombstones are never removed in v0.1.

Verification, in order:
1. The envelope is well formed: field lengths, a known `envelope_version`, sorted unique parents, and no self reference. A failure is an Integrity error.
2. The epoch decides the rest. A `key_epoch` above the header's makes the record PENDING. A lower one is superseded history, which is not PENDING and not an Integrity error (section 14.2). The device keeps both as bytes, and steps 3 to 6 do not run for either. Neither takes part in item state, heads or manifests.
3. AEAD decryption succeeds with the AAD above.
4. The payload's `record_id`, `revision` and `parents` equal the envelope fields. The payload is the only source of `item_id` and `item_type`.
5. The body parses, and its type and `item_type` are known values.
6. Every parent that the device holds, can open under the current key, and has the current epoch has the same `item_id`. An earlier-epoch parent cannot be opened and is skipped (ADR 0007, open detail 18).

A failure at step 1, 3, 4, 5 or 6 is an Integrity error for the record, and the record is quarantined. **Head.** A head is a verified current-epoch record that no other verified current-epoch record lists as a parent. Missing references are PENDING, not errors: a parent, or a head listed by a manifest of the current epoch, that the device does not hold after a pass is PENDING, and so is a listed head whose `key_epoch` is not the header's; a record or item that depends on a PENDING reference does not change item state (section 9). Canonical body: deterministic CBOR (RFC 8949, section 4.2) of the body alone (Planned, M1; the local codec uses a fixed binary layout). Heads with byte-identical canonical bodies are equivalent (ADR 0007, open detail 2).

### 7.3 Item content

Status: Implemented (M1, local vault) for Group, Host, SshKey and KnownHost; Identity and Setting are Planned (M1); Snippet and PortForward are M2. Secret fields use the `betterm-secret` types (ADR 0009), and model structs derive no `Debug` over them (project rule 11). The in-memory index holds the non-secret fields and the sealed envelope. A secret field is read by opening the envelope again, copying the field into its secret type, and zeroizing the rest.

| Entity | Fields | Secret material (ADR 0009) |
|---|---|---|
| Group | id, name. Parent group and notes: Planned (M1) | none in the index |
| Host | id, name, hostname, port, username, group, tags, auth: `Prompt`, `Password`, `Key` (the id of an `SshKey` record) or `Agent`. The core creates password and key logins only, so no UI path makes an agent login yet. The core routes a stored agent login to the SSH agent on Unix (Implemented, M1; the SSH side is Implemented, SSH slice, and Windows is Planned, M1). The host view has no agent kind, so a stored agent host is not listed until the contract adds one (Planned, M1). Until then, an edit of a stored agent host fails with `not-implemented` before anything is written, and a broken local agent is reported as `unreachable`, because the contract has no agent error code (Planned, M1). Notes: Planned (M1); port-forward references: M2 | none in the index; all fields encrypted in records; password: `SecretString` |
| Identity | model struct only; not stored (the codec returns `NotImplemented`). Planned (M1); its form is open (question 40) | password: `SecretString` |
| SshKey | id, name, PEM text of the private key, passphrase (optional). Algorithm, public key and SHA-256 fingerprint: Planned (M1) | PEM: `SecretBytes`; passphrase: `SecretString` |
| KnownHost | hostname, port, algorithm, public key, fingerprint, first seen, last verified, replaced at (none while the key is current) | none; integrity-critical |
| Setting | key, value; model struct only, not stored. Planned (M1) | none |
| Snippet (M2) | name, tags, group references, body | body: `SecretString` |
| PortForward (M2) | label, kind (`local` or `remote` only), bind address and port, target, host reference | none |

Device-local state stays outside the vault: window geometry, backend selection, and backend credentials. Where backend credentials are stored, the OS keychain or the vault, is open (Q15).

### 7.4 Vault header

Status: Implemented (M1, local vault) for the local file's header (the non-server rows below); Decided (ADR 0005, 0006, 0007, 0008), M1 folder, M2 server.

| Field | Plain or encrypted | Notes |
|---|---|---|
| vault_id | plain | 16 random bytes; bound into AADs |
| header_format_version | plain | u32; changes only when the format changes; bound into each wrap's AAD |
| header_revision | plain | u64; increases on every header write, including a password change; the `If-Match` value. It is not a rollback mark, and selection reads no revision (ADR 0011, D3) |
| header_id | plain | 16 random bytes, new for every header write; names the folder file (ADR 0011, D10) |
| writer | plain | 16 bytes, one per device (ADR 0011, D3) |
| attempt_id | under the MAC | 16 bytes; zero for the genesis header (ADR 0011, D2) |
| parents | under the MAC | up to 64 header ids: the leaves the writer had seen (ADR 0011, D3 and D10) |
| key_epoch | plain | u32; the epoch of the Vault Key that the header commits to; changes only in a rotation; covered by the header MAC |
| Argon2id parameters and salt (folder only) | plain | salt at least 16 bytes; checked against the ADR 0009 limits before allocation. Server accounts keep no KDF parameters |
| password wrap, recovery wrap | ciphertext | nonce, ciphertext and the `header_format_version` each was created under |
| header MAC | plain tag | HMAC-SHA256 under the header MAC key (section 6), over the encoding of section 6, which covers `key_epoch`; checked after the Vault Key is unwrapped (section 5.4, step 1); the server cannot check it |

### 7.5 Manifest and local store

Status: Decided (ADR 0007, 0009), M1 folder, M2 server. Implemented (M1, folder): the format below, the sealing and opening under the Manifest Key, the PENDING check of a later epoch, the body sequence check, the missing-reference count, and the write rule of section 5.4, step 6. Planned (M1): the 24-hour rule for a missing head. Plain fields of the manifest, in storage order: `key_epoch` (u32), `sequence` (u64), a 24-byte nonce and the ciphertext. The key is HKDF-SHA256 over the epoch's Vault Key with info `betterm/manifest`. The AAD is `vault_id || key_epoch || "manifest" || sequence`. The plaintext holds `sequence`, which must equal the AAD sequence, and one entry per item: its `item_id` and its sorted head `record_id`s, with entries sorted by `item_id`. Because the body is encrypted, a backend learns neither item identifiers nor deletion status.

Implemented (M1, local vault): the local file holds every record, and lock clears the index and the Vault Key. Planned (M1): the digest of each accepted record, the outbox, high-water marks, quarantine, the sync log and pinned KDF parameters. Its library and migrations are open (Q14).

### 7.6 Server tables

Status: Decided (ADR 0005 to 0008), M2. The server key (ADR 0008) and the OPAQUE OPRF seed and key pair (ADR 0005) live outside the database and the Docker image.

| Table | Fields | Plain or protected |
|---|---|---|
| account | id, normalized identifier, OPAQUE registration record, ciphersuite version, RecoveryAuthKey salt and SHA-256, quota, used bytes, email verified at | identifier plain (needed for lookup); recovery value hashed |
| pending_registration | identifier, OPAQUE upload, invite reference, expires at (24 hours) | identifier plain |
| session | id, account id, SHA-256 of token, login time, idle expiry (7 days, renewed by use), absolute expiry (30 days) | token hashed only |
| step_up | account id, action, SHA-256 of token, expires at (5 minutes), used at | token hashed only |
| staged_registration | staging_id, account id, OPAQUE upload, hash of the step-up token it is bound to (password change), expires at (5 minutes) | token hashed only; the upload is an OPAQUE message |
| header | account id, header_revision, header_format_version, key_epoch, both wraps, header MAC, current flag | wraps and MAC are ciphertext or tags |
| record | account id, record_id, revision, parents, key_epoch, envelope_version, size, cursor sequence, received at, raw bytes | envelope ciphertext; `item_id` and `item_type` are not visible |
| manifest | account id, key_epoch, sequence, raw bytes | ciphertext |
| throttle | keyed identifier hash, client IP, consecutive failures, last failure, next allowed attempt | keyed HMAC; cleared after 24 hours without failure |
| invite | SHA-256 of code, expires at, consumed by | digest only |

## 8. Server API surface

Status: Decided (ADR 0005 to 0008), M2, unless a row says otherwise. The API is versioned under `/v1`. Bodies are JSON with base64url binary fields, except record and manifest bodies, which are raw bytes. Sessions use `Authorization: Bearer`. A step-up token travels in the `Step-Up-Token` header (set in M2; ADR 0008, open detail 14), never in a URL. Errors are `{"code": "...", "message": "..."}`; codes are stable. Where the ADRs name no status code, this table chooses one (section 14.2). Every row is M2 except `GET /v1/health`. Folder vaults use no route in this table; the folder backend performs the operations of section 5.4 on files.

| Method and path | Authentication | Success | Other responses | Milestone |
|---|---|---|---|---|
| GET /v1/health | none | 200 `{"status":"ok"}` only | none | M0 (Implemented) |
| POST /v1/accounts/start | none; flood limit | 200 registration response; same for taken and free identifiers | 403 `registration_disabled` (closed mode, fixed body); 400; 429 | M2 |
| POST /v1/accounts/finish | none; flood limit | 202 pending verification (open mode); 201 (invite mode; a valid invite use consumes the code, taken or free); same for taken and free | 403; 400; 429 | M2 |
| POST /v1/accounts/verify | single-use token in the body | 200 `{"status":"verified"}` | 400 `invalid_token` for every invalid, used or expired token | M2 |
| POST /v1/sessions/start | none; throttled | 200 OPAQUE credential response; same shape for unknown identifiers | 400; 429 | M2 |
| POST /v1/sessions/finish | none; throttled | 200 `{session_token, idle_expires_at, absolute_expires_at}` | 401 `login_failed`; 429 | M2 |
| POST /v1/account/step-up/start | none; throttled; body: identifier, `action`, OPAQUE request | 200 OPAQUE credential response and `state_id` | 400 (action outside the list, or malformed); 429 | M2 |
| POST /v1/account/step-up/finish | none; throttled; body: identifier, `action`, `state_id`, OPAQUE finalization | 200 `{step_up_token, expires_at}`; no session | 400; 401 `login_failed`; 429 | M2 |
| DELETE /v1/sessions/current | session | 204 | 401 | M2 |
| POST /v1/sessions/revoke-all | session | 204; ends every session of the account | 401 | M2 |
| GET /v1/account | session | 200 quota, used bytes, ciphersuite version | 401 | M2 |
| POST /v1/account/password/registration | session and step-up `password_change`, both stages (the token is not consumed) | 200 `{staging_id, registration_response}` for stage `evaluate`; 204 for stage `upload` | 403 `reauth_required`; 409 `registration_missing` (upload with a missing or expired `staging_id`); 400; 401 | M2 |
| POST /v1/account/recovery | RecoveryAuthKey in body; throttled | 200 full header (section 7.4), with no OPAQUE record and no verifier | 401 `recovery_failed` (unknown identifier and wrong key alike); 429 | M2 |
| POST /v1/account/recovery/reset/registration | RecoveryAuthKey; throttled; no step-up token | 200 `{staging_id, registration_response}` for stage `evaluate`; 204 for stage `upload` | 401 `recovery_failed`; 409 `registration_missing` (upload with a missing or expired `staging_id`); 400; 429 | M2 |
| POST /v1/account/recovery/reset | RecoveryAuthKey; throttled; no step-up token (the one exception) | 204; all sessions and step-up tokens revoked; no session issued | 401 `recovery_failed`; 412; 409 `registration_missing`; 400 `invalid_write`; 429 | M2 |
| GET /v1/vault/header | session | 200 header, `ETag: "<header_revision>"`; `get_header(None)` maps here, and any other revision returns 404 | 401; 404 | M2 |
| PUT /v1/vault/header | session and step-up token whose action is `write_action` (rules below); `If-Match` required | 200 new header and ETag; for `password_change` also the new session | 400 `invalid_write` (`write_action` differs from the derived action; both a new RecoveryAuthKey and a new registration; a changed `key_epoch` or recovery wrap); 403 `reauth_required`; 409 `registration_missing`; 412; 413 `too_large`; 428 without `If-Match`; 401 | M2 |
| GET /v1/vault/manifest | session | 200 manifest bytes | 404 when none exists; 401 | M2 |
| PUT /v1/vault/manifest | session; `If-Match` = expected sequence (0 when none) | 200 | 412; 400 when sequence is not expected + 1; 413; 507 `quota_exceeded`; 401 | M2 |
| GET /v1/records?after=&limit= | session | 200 metadata page (`record_id`, `revision`, `parents`, `key_epoch`, `size`) and next cursor; no ciphertext | 400 bad cursor; 401 | M2 |
| GET /v1/records/{record_id} | session | 200 record bytes | 404; 401 | M2 |
| PUT /v1/records/{record_id} | session | 201 when absent; 200 `Identical` when bytes are equal | 409 `integrity` when bytes differ; 400 `malformed`; 413; 507; 401 | M2 |
| DELETE /v1/account | session and step-up `account_delete` | 204; all data and sessions deleted | 403 `reauth_required`; 401 | M2 |

Rules for every endpoint:
- **Identifiers.** Normalized with NFC, trimmed and lowercased before lookup. They travel in bodies, never in URLs or query strings. A malformed identifier gets a fixed `400`.
- **Uniform responses.** For known and unknown identifiers, status, headers, body shape and timing bucket match, including a `429` with the same body. Buckets lie on a 100 ms grid from receipt (ADR 0008; numbers confirmed in M2).
- **Throttling.** `id_hash = HMAC-SHA256(server_key, normalized identifier)`. Throttle records are keyed by (client IP, `id_hash`) and count failed attempts only: a failed login or step-up finish, a failed recovery, or a wrong RecoveryAuthKey. After `n` consecutive failures the pair waits `min(2^(n-1) s, 900 s)` after the last failure; refusals are `429` with `Retry-After`. A success clears the pair. No counter is keyed by identifier alone.
- **Client IP and caps.** The socket peer, or the rightmost `X-Forwarded-For` entry not in `trusted_proxies` (CIDR list, empty by default); `Forwarded` and `X-Real-IP` are ignored. A general per-IP limit covers unauthenticated endpoints. Account caps and daily creations per IP are checked before any identifier is processed.
- **Transport and logs.** HTTPS only. A non-loopback bind without TLS is refused unless `BETTERM_ALLOW_INSECURE_HTTP=1`, which logs a warning. TLS 1.2 minimum; `Strict-Transport-Security: max-age=31536000` with TLS. No CORS. Responses that carry OPAQUE messages, recovery values, session tokens or step-up tokens send `Cache-Control: no-store`. Logs hold method, path, status and client IP only.
- **Registration.** Three modes, set in configuration; closed is the default. Closed: every registration route returns `403 registration_disabled`. Invite: a single-use 32-byte code, stored as a SHA-256 digest, valid 7 days. Any valid use consumes it, whether the identifier is taken or free, so the response reveals nothing about the identifier. No email is sent. Open: anyone may register. The server refuses to start in open mode without outgoing email (SMTP). Every open-mode account is verified by email; an unverified registration is held as a pending record for 24 hours and then expires. The hosted instance requires a verified email. The verification token travels only in the body of `POST /v1/accounts/verify`; the email link opens a page whose URL fragment carries the token, and the page sends it in that body. For a taken identifier the server sends the owner a notice, at most once per identifier per 24 hours, and creates nothing. Responses are identical for taken and free identifiers in every mode that accepts registrations (ADR 0008).
- **Step-up.** A route marked step-up needs a token from a step-up login finish, valid for 5 minutes and bound to one action and one account. The action is the one in the table row. For `PUT /v1/vault/header` the action is the body's `write_action`, which the server derives: `recovery_auth_change` when the body carries `recovery_auth_key` (a rotation commit), `password_change` when the body carries a new password wrap from a staged registration (a password change), and `header_write` otherwise. A token issued for one action cannot authorize another. Several requests of its action may use the token within its validity. Only the final commit of that action consumes it, in the same transaction; a request that fails earlier, for example with `412`, does not. A missing, expired, used, wrong-action or wrong-account token gets `403 reauth_required`, the same for every cause. An action outside the list gets `400` at the step-up start. A password change and an account deletion revoke every session and every outstanding step-up token. A stolen session token alone cannot perform these actions; a stolen password still can (ADR 0005, ADR 0008; THREAT_MODEL A12). `POST /v1/account/recovery/reset/registration` and `POST /v1/account/recovery/reset` are authenticated by RecoveryAuthKey, take no step-up token, change the password slot and the OPAQUE registration, and revoke all sessions. This is the one exception to the step-up rule (ADR 0005, ADR 0006).
- **Records and quota.** Absent bytes are stored (201); identical bytes succeed (200); different bytes are `409 integrity`. The server reads plain envelope fields to index records and never decrypts them. Quota: 64 MiB per account by default, configurable, counting stored bytes including envelope fields. A shared 1 MiB headroom pool above the quota admits any record, tombstone, header or manifest of at most 4 KiB. The server cannot tell record types apart, so this is a fairness trade-off, not a security control. Larger writes stop at the quota (ADR 0007).

## 9. Error handling

Status: Decided (ADR 0005, 0007, 0008), M1 and M2.

- Each crate defines typed errors. No error carries key material, plaintext, passwords, host names or session output (rules 4 and 5). `CryptoError::Decryption` covers every AEAD failure. `betterm-core` maps crate errors to stable UI codes; message text lives in Fluent files (ADR 0010). Login and recovery failures map to the uniform `401` bodies of section 8. A step-up failure maps to `403 reauth_required`; the UI asks for the password again and starts a step-up login. A missing staged registration (`409 registration_missing`) repeats the registration stages after a fresh step-up. Neither is a sync error.
- Fail closed: a host-key mismatch is a hard block; a record that fails verification is quarantined; a fork stays open until the user resolves it; an unknown merge outcome is an Integrity error, never a guess. Retries use capped exponential backoff with jitter and a bounded count. Records are immutable and applies are transactional, so an interrupted sync resumes from its last committed state.

Client action per `SyncError` variant (Decided, ADR 0007; M1 folder, M2 server):

| Variant | HTTP | Meaning | Client action |
|---|---|---|---|
| Unauthenticated | 401 | session missing, expired or revoked | Stop network sync for the account; keep records unsynced; start an OPAQUE login; no retry until a session exists |
| QuotaExceeded | 507 | a write would exceed the quota and the headroom pool does not admit it | Stop those writes; keep records unsynced; keep pulling; show quota state. Writes of at most 4 KiB continue while the pool has room; retry after space is freed or the quota is raised |
| RateLimited `{retry_after}` | 429 | server limit reached | Wait at least `retry_after`, resend the same bytes, keep the outbox; show nothing unless it persists |
| TooLarge | 413 | record, header or manifest over its size limit | Do not resend the same bytes; mark the change blocked; ask the user to shorten the item |
| PreconditionFailed | 412 | expected `header_revision` or sequence is stale | Manifest: fetch, verify, rebuild, retry automatically. Header: fetch and verify; a rotation restarts from section 5.6, step 5; a password change restarts from section 5.5, step 1; any other change is repeated by the user; never applied silently |
| Integrity | 409, or client-side | decryption fails, a repeated field differs, a `record_id` has different bytes, a header or manifest MAC fails, or a missing head or parent (a listed head whose `key_epoch` is not the header's counts as one) is still missing 24 hours after it was first found missing | Do not apply; quarantine a record (keep its bytes, exclude it from heads, list it in the sync log); continue; refetch once; a repeat stays reported |
| RollbackDetected | — | Removed. Rollback is detected by key epoch only (ADR 0011, D3, D8) | — |
| Unavailable | 5xx, timeout, network | no usable response | Back off with jitter; keep working offline; change no state |

PENDING is not a `SyncError` variant and has no row. A record or manifest with a `key_epoch` above the header's, and a head or parent that the backend has not returned yet, is kept and not applied. A record or manifest with a lower `key_epoch` is superseded history: kept, not PENDING, and not an Integrity error. A missing head or parent, and a listed head with another epoch, is retried with exponential backoff and jitter (first retry after 30 seconds, doubling, capped at one hour; ADR 0007, open detail 21) for up to 24 hours from the first pass that found it missing. After that it is reported to the user as an Integrity error in the sync log, and the other items continue. A pass that fails with `Unavailable` does not start the count. The server backend never produces a missing head.

## 10. Concurrency model

Status: Decided (ADR 0001, 0007), M1 client, M2 server.

- `betterm-core` owns a tokio runtime handle. Tauri commands are async, and nothing on the UI path blocks on filesystem, crypto or network work. Argon2id runs on tokio's blocking pool. The local vault's create, unlock and restore commands are synchronous and do not meet this yet (question 41).
- Each SSH connection has one owning task. Commands and events use bounded `mpsc` channels; a full channel makes the sender wait. The session registry lock covers lookup and insert only, never an await. The SSH slice implements these three rules (Implemented, SSH slice).
- The local store has one writer task; reads use snapshots. Each vault runs at most one sync; triggers coalesce. Each record is built once and stored in the outbox with its bytes, so a retry resends the same bytes, which the acceptance rule answers with `Identical`.
- The server serializes each record and header write in a `BEGIN IMMEDIATE` transaction that also assigns the cursor sequence (Postgres needs a commit-ordered outbox and an ADR; ADR 0007). Folder and S3 backends cannot enforce `If-Match` or expected sequences, so concurrent headers become a header fork and concurrent manifests take the next sequence (ADR 0007).
- Cancellation is a token passed to transfers, sync runs and prompts; cancelling a session sends an SSH disconnect first. Locking drops the Vault Key and clears the index in one step (Implemented (M1, local vault)).

## 11. Testing strategy (Planned, except the SSH slice and local vault tests; the milestone is named in each item)

- **SSH slice tests (Implemented, SSH slice).** Unit tests of betterm-ssh and betterm-core run in CI with `cargo test --workspace --locked`. The nineteen fixture tests in `crates/betterm-ssh/tests/integration.rs` are ignored by default: password login, Ed25519 key login, an encrypted Ed25519 key with its passphrase, an encrypted key with a wrong or missing passphrase, a key the server does not list, agent login, a refused key or password that falls through to the next method, all methods refused, wrong password, unknown host key with its fingerprint, changed key as a hard block, output events, PTY resize, exit status, close, zero size refused, and an unknown subsystem refused. `scripts/ssh-integration.sh`, run as root, starts a throwaway OpenSSH server on 127.0.0.1:2222 and an ssh-agent that holds the plain and the encrypted keys, runs the ignored tests of betterm-ssh, betterm-sftp and betterm-core, and stops the server and the agent. The CI job `ssh-integration` runs the script. The fixture makes its keys on the first run in its directory and reuses them after that. The passphrase of the encrypted key is random and is kept in that directory with mode 600. No key or passphrase is in the repository.
- **Crypto vectors and limits (M1).** Implemented (M1, local vault) for the RFC 9106 (Argon2id), RFC 5869 (HKDF-SHA256) and XChaCha20-Poly1305 IRTF draft vectors and the limit tests. Implemented (M1, local vault): Betterm vectors for the account wrap, recovery-auth, manifest and header labels of section 6, the header MAC over the file layout, and the slot and record AAD encodings, generated by `scripts/gen-betterm-vectors.py` with the Python `cryptography` package as reference. Planned (M1): the wrap AEAD vector with the Betterm AAD, and the Argon2id vector with Betterm parameters. Negative tests: each AAD field altered, each envelope region flipped, truncation, a wrong password, a wrong Recovery Key and a MAC mismatch all fail. Every ADR 0009 limit and default is asserted, and out-of-range values fail before allocation.
- **Merge property tests (M1).** Implemented (M1, local vault) for `heads` in `crates/betterm-vault/src/merge.rs`: the definition of a head, no record dropped, order independence, a resolution record leaves one head, other items are ignored, and a repeated record id is an integrity error (`merge/tests.rs`). The nightly run with 200000 cases is in `.github/workflows/nightly.yml` and is Planned (M1) until its first green run. Implemented (M1, local vault): the index that keeps forks and writes the identical-body resolution record on open (`vault/settle.rs`, tested in `vault/tests.rs`). Planned (M1), for the sequences below, which need the sync backend: operation sequences across simulated devices and a backend that reorders, duplicates, delays and withholds records. Invariants: no acknowledged edit is lost (it is a head, a parent of a later record, or in history); convergence at a fixed point; idempotent pull and push; no resurrection of a seen tombstone; identical-body forks resolve with one record and no user action; a resolution never lists an unfetched parent; two-device races converge within one more round; PENDING and superseded epochs never change item state; a rotation that races a write under the old epoch loses no write; a crash at any rotation step leaves a state that the next pass completes. A fixed seed corpus runs on every change; a longer run is nightly.
- **SSH integration and canary (M1, M2).** Implemented (M1): `scripts/ssh-integration.sh` runs the SSH, SFTP and core integration tests against a local OpenSSH server, in the CI job `ssh-integration`. The tests cover password and public-key logins, encrypted keys, agent logins and the order of methods, the host-key cases, PTY resize and SFTP operations, including a file at the 100 MiB transfer limit that round-trips with matching content. Planned (M1): agent logins on Windows, 100 MB output, known-host reset, and the scan of logs and standard error (THREAT_MODEL I6). The canary scan of the data folder and the vault file is Implemented (M1, local vault). Port forwards (M2) carry data both ways. The M1 fixture uses a host OpenSSH server, not Docker; question 22 covers the macOS and Windows fixtures.
- **Server API, OPAQUE and step-up (M2).** Contract tests for each row of section 8 against an in-process server with in-memory SQLite: idempotent PUT, 409 on different bytes, cursor paging, `If-Match` and sequence preconditions, quotas, throttling, and uniform responses for known and unknown identifiers (shape and timing bucket measured; ADR 0008). Step-up tokens are refused when missing, expired, used, issued for another action or another account, and each refusal returns the same `403`. RFC 9807 vectors where the RFC provides them; a test proves the server never runs the key-stretching function (ADR 0005, open detail 10).
- **Migrations, backends and other (M1, M2).** A database from the previous schema migrates without loss. One conformance suite runs on each backend (folder M1, server M2, S3 Planned): record immutability, identical-bytes acceptance, preconditions where present, listings and cursors, and fork and rollback handling. Fuzzing of envelope, header, manifest and wire decoders runs in M2. The en-XA pseudolocale renders every screen, and untransformed text fails (ADR 0010, M1). License, advisory and dependency-rule checks run in CI (M0).

## 12. Platform notes

- **Desktop webviews.** WebKitGTK, WKWebView and WebView2. xterm.js input (IME, clipboard, selection, fonts) is checked on each in M1 (Decided, ADR 0001).
- **Keychain.** macOS Keychain, Windows Credential Manager and the Linux Secret Service, through `keyring`. Holds the session token and backend credentials (Decided, ADR 0005 and section 14.2; M1). The device salt is not stored in v0.1 (ADR 0011, ruling 4B). Without a Secret Service the cache is off (Q18).
- **Packaging and telemetry.** GitHub releases in v0.1, then Homebrew, winget and Flatpak; Flatpak needs D-Bus and network access (Planned, M1 for releases). No telemetry by default; any reporting is opt-in with no tool chosen (Q23). Planned (M1).
- **Mobile (M3, M4).** Android uses the Android Keystore through a plugin; sessions are droppable and reconnect on foreground; the layout is touch-first with the 10-key accessory row (DESIGN.md section 8) (Planned, M3). iOS suspends sockets in the background, so reconnect logic comes first and Mosh second; Mosh is not an SSH channel (Q21) (Planned, M4).
- **Localization.** Fluent for core, server and UI; en-US source, ru first translation, en-XA pseudolocale; Weblate; glossary at `docs/i18n/glossary.md`; Russian plurals `one`, `few`, `many`, `other`; locale override per device, not synced; fonts and translations bundled. Decided (ADR 0010), M1 for core and UI, M2 for the server.

## 13. Milestones

**M0: foundations.** Deliverables:
- This file, `THREAT_MODEL.md`, `DESIGN.md` and ADRs 0001 to 0010 exist, and ADR 0004 is in `0004-license.md`. Implemented (M0) for the files present.
- Workspace with eight crates: `betterm-secret`, which holds the secret types (Implemented, M0); `betterm-ssh` and `betterm-core` (Implemented, SSH slice); five M0 stubs. `apps/desktop` and `apps/ui` are created for the SSH slice (Implemented, SSH slice). Lints: `unsafe_code` is forbidden, and `clippy::unwrap_used` and `clippy::expect_used` are denied, with tests allowed through `cfg_attr`. Implemented (M0) in `Cargo.toml`. The CI clippy job that enforces them exists; its first green run is Planned (M0).
- License texts: `LICENSE-MPL` is the official MPL 2.0 text (Implemented, M0). `LICENSE-AGPL` is present (Implemented, M0), copied from the SPDX license-list-data text (`https://raw.githubusercontent.com/spdx/license-list-data/main/text/AGPL-3.0-or-later.txt`), because gnu.org was unreachable from the build environment. ADR 0004 and README state this source. The check against `https://www.gnu.org/licenses/agpl-3.0.txt` before the first release is Planned (M0). Each `Cargo.toml` carries its license field (Implemented, M0).
- CI in `.github/workflows/ci.yml` (Implemented, M0): `cargo fmt --all --check`, `cargo clippy` with warnings denied, `cargo test` on Linux, macOS and Windows; a cargo-deny job with `deny.toml`; an MSRV job on Rust 1.89; a dependency-rules job. The jobs have green runs on the branch (for example run 46037713451 at 41ccb86). The `ssh-integration` and `protocol-model` jobs are Implemented (M1): both have green runs on the branch, for example run 46138273937 at 7905c18. Every cargo command that accepts `--locked` uses it; `cargo fmt` does not accept it. Action references use major tags; SHA pinning is Planned (M0).
- `scripts/check-dependency-rules.mjs` enforces the table of section 4 from `cargo metadata --no-deps --locked`, and checks each crate's license against ADR 0004. Implemented (M0) for the table in the repository, which includes `betterm-secret`; the transitive check is Planned (M1). `GET /v1/health` returns `{"status":"ok"}` only, and the README documents it (Implemented, M0).

Exit criteria:
1. CI is green on all three platforms for format, lint and tests; every cargo command that accepts `--locked` uses it.
2. The cargo-deny and MSRV jobs pass.
3. The dependency-rule check passes on the tree and fails on a seeded violation.
4. The lints above are in force, and the health route and README match section 8.
5. `LICENSE-AGPL` (from the SPDX source, checked against gnu.org before the first release) and `LICENSE-MPL` are present, and each `Cargo.toml` carries its license field.

**M1: v0.1 desktop.** Local vault with unlock; hosts and groups; identities and SSH keys; SSH terminal with tabs, host-key verification, hard block and reset; basic SFTP; folder sync with fork resolution; recovery code generation, one-time display and restore for folder vaults; desktop unlock cache (dropped from v0.1, ADR 0011); desktop packages; English and Russian messages. Decided (ADR 0001, 0005 to 0010), M1. Replacements of the M0 code: the envelope drops `item_id` and `item_type` in favor of the encrypted payload, and gains `key_epoch` and `envelope_version` in its AAD (section 7.1), and `ItemType` moves from `betterm-sync` to `betterm-vault` (Implemented (M1, local vault)). No backend implements the ADR 0007 `SyncBackend` operations yet (Planned, M1). The SSH slice already has tabs, host-key verification and the hard block (Implemented, SSH slice); known-host reset remains M1 (Decided), and vault-backed known hosts are Implemented (M1, local vault).

Exit criteria:
1. Vectors (Argon2id, HKDF, AEAD with AAD, the header MAC and each wrap) and merge property tests pass on all three platforms; the nightly run has no open failures.
2. SSH integration tests pass for password, public-key and agent authentication, and the host-key cases.
3. A 100 MiB SFTP upload and download match the original content.
4. A canary secret appears nowhere in the data directory, the local store or the logs.
5. A clean profile restores a folder vault with only the Recovery Key, then sets a new master password.
6. Two profiles syncing through a shared folder produce a fork; both bodies remain in history; the UI shows both; an identical-body fork resolves with no user action.
7. Limits tests pass, and out-of-range KDF values are rejected before allocation.
8. Each package installs and starts on a clean machine or VM.
9. A rotation interrupted at any step leaves a state that the next pass completes, and a device that has not seen the commit treats N+1 data as PENDING.

**M2: v0.2 server, OPAQUE, snippets, forwarding, quick connect.** `betterm-server` with its Docker image; OPAQUE login and registration; step-up login; the three registration modes and verification; server sync; recovery and reset for server accounts; snippets; local and remote port forwarding; quick connect (`user@host:port`; the slice's quick connect dialog saves no host, Implemented, SSH slice; question 27 stays open); server messages in Fluent. Decided (ADR 0005 to 0008, 0010), M2.

Exit criteria:
1. The server API tests pass, including the Docker run.
2. Two devices sync through the server and resolve a forced fork.
3. Quota, headroom and rate-limit behavior match section 8; known and unknown identifiers match on every uniform response, including `429`.
4. The OPAQUE vectors pass, and the server never runs the key-stretching function.
5. A clean profile restores a server account with the Recovery Key and sets a new password.
6. Port-forwarding tests pass: data flows both ways, and forwards stop when their session closes.
7. A database from the previous schema migrates without loss.
8. Server documentation covers TLS, trusted proxies, environment variables, the OPRF seed and key pair, and backup and restore.
9. Each route that checks a step-up action refuses a request without a fresh token for that action, and a token is refused after its consuming commit, for another action, or after five minutes.

**M3: v0.3 Android.** Tauri 2 Android build; keystore-backed device salt and cache key; reconnect on foreground; touch-first layout. Planned (M3).
Exit criteria:
1. The M1 SSH suite runs from a device or emulator against the OpenSSH container.
2. The local cache unlocks offline with the password and no network request (biometric unlock is Q17, not this exit).
3. Sessions reconnect within a time limit, set and tested in M3; the canary test passes for app storage.
4. The key-stretching set runs within the memory budget of the reference low-memory phone (Q31).

**M4: iOS, Mosh, command palette, dual-pane SFTP.** iOS app passing the M1 SSH suite; Mosh sessions; command palette polish; dual-pane SFTP browser; the team vault design, accepted as an ADR and written in `docs/design/` with no team code. Planned (M4).
Exit criteria:
1. The iOS app passes the M1 SSH suite; background and foreground cycles reconnect sessions to their tabs.
2. A Mosh session survives a client IP change in the test harness.
3. The command palette is fully keyboard-operable, with tests; the dual-pane browser transfers as scoped in Q20.
4. The team vault design is accepted as an ADR.

Not in v0.1 and not planned before M4: teams, SSO, iOS, AI features, plugins.

## 14. Open questions

### 14.1 Open

Each question needs a decision by the milestone or date named. Questions 1 to 6, 11, 13 and 28 are answered and removed: Q1 by ADR 0004, Q2 and Q3 by ADR 0008 and ADR 0006, Q4 by ADR 0009, Q5 and Q6 by ADR 0005, Q11 by ADR 0007, Q13 by ADR 0006, Q28 by ADR 0007. Questions 8, 32 and 33 are answered by the envelope change of section 7.1: `item_id` and `item_type` are encrypted, and `envelope_version` is bound. Question 34 is answered by ADR 0005 (open detail 5) and ADR 0006 (Recovery authentication): the RecoveryAuthKey verifier changes only in the rotation commit, and the API has no route of its own for it. Question 37 is answered by ADR 0006 (Header MAC checks) and ADR 0007 (Header): the header MAC covers `key_epoch` (section 6). Their numbers are not reused.

7. **Record padding** to size buckets: storage against size privacy. Decide in M2.
9. **Signed head checkpoints** (ADR 0003, open question 9): detection of omitted records and rollback by new devices, or a first-sync confirmation that shows the item count and last change time (THREAT_MODEL section 10, item 6). Decide before wide server deployment.
10. **Compaction** of records, tombstones, manifests, headers and earlier-epoch records (ADR 0003, open question 10; ADR 0007, open details 6 and 27). The largest open risk to the quota. It also decides whether a delete request exists, and how orphans of an aborted rotation are garbage-collected under the quota rules (section 5.6; ADR 0006, open detail 5). Decide before wide server deployment.
12. **Rollback acceptance screens.** Header forks are closed (section 5.4, step 1). The user accepts the older state or stops (ADR 0007); the screens and procedure are not designed (DESIGN.md question 12). Decide in M1.
14. **Local store library and migrations** (ADR 0002, this document). Decide with an ADR before M1 starts.
15. **Backend credentials.** Device keychain (proposed) or vault. Decide in M1.
16. **Lock behavior: auto-lock timing and the v0.2 setting that may keep SSH sessions open on lock.** Whether v0.1 closes sessions on lock is decided (ADR 0011, ruling 3A; section 5.1): it does, and the sessions close first. Decide the auto-lock timing before M1 ships and the v0.2 setting before M2 ships.
17. **Biometric unlock** and its relation to the cache. It cannot replace the password under ADR 0005 without a new decision. Decide in M3.
18. **Linux without Secret Service.** Proposed: cache off, password at each launch. Confirm in M1.
19. **SFTP resume and temporary naming.** Decide in M1.
20. **Host-to-host transfers** in the dual-pane browser. Decide before M4.
21. **Mosh approach:** own implementation, library, or system client. Decide before M4 work.
22. **macOS and Windows SSH fixtures.** Docker fixtures or native OpenSSH. Decide in M1.
23. **Crash reporting:** whether any opt-in reporting exists, and with which tool. Decided for M1 (proposal, for the maintainer to confirm): no reporting tool is built in v0.1, and no crash report leaves the device. The default panic output goes to standard error only. The test `a_panic_message_built_from_secret_types_shows_no_canary` in `crates/betterm-core/tests/canary.rs` covers the panic path. Opt-in reporting, if added later, needs a new decision and its own redaction filter (THREAT_MODEL I31).
24. **Postgres.** The trigger for supporting it; needs an ADR and a commit-ordered outbox (ADR 0007).
25. **Code signing and update channel.** Decide before the first public release.
26. **Hosted operations:** account deletion retention and data export. Decide before the hosted instance opens.
27. **Quick connect** saves its host or not. Decide in M2.
29. **Password input path.** The master password passes through the webview. Whether unlock input can be native to the shell. Decide before M1 ships.
30. **Team vaults.** Designed in M4, not built.
31. **OPAQUE key-stretching set.** Status: Proposed (ADR 0005). The set is m = 64 MiB, t = 3, p = 2 (ADR 0005, open detail 3; ADR 0009, open detail 1). The M1 benchmark confirms it before M2 ships, and the M3 phone check passes before v0.3. The phone check comes after M2 ships, so a change it forces is a migration (ADR 0005).
35. **Writes under an old epoch after a commit.** Whether the server refuses epoch N writes after a commit. Decide in M2 (ADR 0007, open detail 20).
36. **Verification page.** The host and route of the page that reads the token from the URL fragment (ADR 0008, open detail 13). Decide in M2.
37. **Server key and endpoint pinning.** A user-visible fingerprint of the OPAQUE server key for comparison at signup, and TLS certificate or public-key pinning for the official endpoint (THREAT_MODEL section 10, items 3 and 5; ADR 0005, open detail 2). Decide in M2.
38. **Master password strength.** The strength threshold (60 bits proposed) and the passphrase recommendation (THREAT_MODEL section 10, item 4). Decide in M1.
39. **Registration for an identifier with a pending record.** ADR 0008 does not say whether it is answered as free or taken. Proposed: a new verified registration replaces the pending record, with the same response (THREAT_MODEL section 10, item 19). Decide in M2.
40. **Status labels for built M1 features.** Host and group editing, the OpenSSH config import, the basic SFTP client and panel, and the `Identity` model are in the code, but this document labels none of them. `Identity` is modelled and not stored. Decide the labels, and whether `Identity` is stored, in M1.
41. **Threading of the vault commands.** The create, unlock and restore commands are synchronous, so Argon2id runs on the command path (section 10). Decide before M1 ships whether they move to the blocking pool.
42. **OS keychain and the Vault Key.** Whether the OS keychain caches the Vault Key itself, or only the device salt, with the Vault Key wrapped in the local cache file as section 5.1 describes. Decide in M1 (ADR 0005; question 15).
43. **Key lookup on decryption failure.** `Vault::get_ssh_key` returns an error, not an absent value, for a key record that fails to decrypt, and `None` only when no live key has the id. Decide before M1 ships whether the UI sees that error or an absent key.

### 14.2 Conflicts resolved and picks made

Conflicts resolved in this document (this document does not edit the ADRs):
- **OPAQUE constants.** Resolved by ADR 0005 (Crate placement): the ciphersuite wrapper and the key-stretching constants live in betterm-crypto, and betterm-sync holds OPAQUE messages as bytes.
- **Header counters and fork choice.** `header_revision` counts every header write and is the `If-Match` value. It is not a rollback mark (ADR 0011, D3). `header_format_version` changes only when the format changes and is bound into each wrap's AAD. They are separate counters (ADR 0005, ADR 0006). A header fork is two leaves of one parent at one epoch. The leaf whose writer identifier sorts higher is selected, and the other is archived (ADR 0011, D3, fork rule B; section 5.4, step 1). Decided (ADR 0011, D3).
- **Unlock cache.** Not in v0.1 (ADR 0011, ruling 4B). Where a later version adds it, the master password is still required, and the cache removes only the server round trip (ADR 0005).

Picks:
- **OPAQUE suite.** The ciphersuite wrapper and the key-stretching constants live in betterm-crypto (ADR 0005, Crate placement). betterm-sync carries OPAQUE messages as opaque bytes. betterm-core runs the client steps; betterm-server uses the ciphersuite type and never calls the key-stretching function. The label `betterm/opaque/v1` is proposed (ADR 0005, open detail 1).
- **Record bytes.** Records are stored and sent as their envelope encoding of section 7.1. The local file uses a fixed binary layout, and the deterministic CBOR for bodies is Planned (M1). In bodies a `record_id` is 16 raw bytes; in a path or folder name it is 32 lowercase hex digits, because raw bytes cannot appear in a URL (ADR 0007, open detail 1).
- **`item_type` encoding.** One byte, inside the encrypted payload, defined in betterm-vault: Group 1, Host 2, Identity 3, SshKey 4, Snippet 5, KnownHost 6, PortForward 7, Setting 8.
- **Route names.** Account and session routes follow ADR 0005, open detail 5. The password change and the reset each use a registration route with the stages `evaluate` and `upload`, and a commit (section 5.5; section 5.6). `/v1/account/recovery` is the recovery endpoint. Verification is `POST /v1/accounts/verify` (ADR 0008).
- **RecoveryAuthKey verifier.** It changes only in the rotation commit: `PUT /v1/vault/header` with `write_action` `recovery_auth_change` stores it with the header and the recovery wrap (ADR 0005, Step-up authentication; ADR 0006, Recovery authentication). No other route changes it.
- **Session token in the keychain.** Kept so that sync resumes after a restart. It is a bearer credential and revocable on the server.
- **Manifest fields.** `key_epoch` (u32) and `sequence` (u64) are plain beside the ciphertext, so the server can check the sequence and the epoch without decrypting (ADR 0007, open detail 26). `If-Match` carries the expected sequence, 0 when no manifest exists.
- **Step-up window.** A step-up token is valid for 5 minutes from the step-up login finish, bound to one action and one account, consumed by the commit of its action, and stored as a SHA-256 digest (ADR 0005, open detail 12; ADR 0008). Every header write needs a token (section 8).
- **Size limits.** A record is at most 256 KiB, and a header or manifest at most 1 MiB; larger writes return `413`. A rotation whose commit fails restarts from the current state (section 5.6, step 5; ADR 0007, open detail 4; ADR 0006, open detail 5). Both values are proposed.
- **Status codes.** Where the ADRs name none: 201 and 200 for record writes; 202 for a pending verification; 403 `reauth_required` for step-up; 409 `registration_missing` for a missing or expired staged registration; 400 `invalid_write` for a contradictory or misnamed header write; 412 and 428 for preconditions; 507 for quota; 409 for integrity.
- **PENDING and superseded epochs.** Decided (ADR 0007, Key epochs and rotation; ADR 0006, Key epoch rules), M1 and M2 (sections 7.2 and 9). A record or manifest whose `key_epoch` is above the header's is PENDING. One below it is superseded history: kept, not used for heads, not PENDING and not an Integrity error. A listed head whose `key_epoch` differs from the header's is PENDING for 24 hours, then an Integrity error. Applying PENDING to any other value would make every superseded record PENDING after the first rotation, and no device could finish a sync (ADR 0007, open detail 24; ADR 0006, open detail 7).
