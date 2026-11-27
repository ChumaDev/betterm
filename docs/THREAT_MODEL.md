# Betterm Threat Model

Status: draft. Covers v0.1 (desktop) in full and v0.2 (server sync with OPAQUE) where the decided design constrains it. Last updated: 2026-11-27.

Numbering: adversaries A1 to A12 and invariants I1 to I50 are stable identifiers. Section 10 keeps its item numbers; closed items are named in its introduction.

Status labels. Each control carries one label. **Implemented (Mx)**: present in the code at that milestone. **Decided (ADR n, Mx)**: fixed by the ADR and built in that milestone. **Planned (Mx)**: a requirement with no ADR yet, built in that milestone. **Proposed**: a value that an ADR names but that is not yet confirmed; it is confirmed at the milestone the control names. Controls are written as requirements ("must"). Only an Implemented control is described as in effect. **Implemented (SSH slice)** is defined once, in the ARCHITECTURE status legend.

## 1. Scope and assumptions

This document states what Betterm protects, from whom, what the design requires to protect it, and what risk remains. Requirements are restated as testable invariants in section 8. Accepted risks are marked "Residual" in section 6 and collected in section 9.

In scope: the desktop application (betterm-core, betterm-ssh, betterm-sftp, betterm-vault, the Tauri shell and webview), the sync backends, betterm-server, and the build and CI pipeline. Out of scope for this version: team vaults, SSO, iOS, Mosh, plugins, and automated text generation. Mobile-specific risks are a known gap until an addendum exists, before M3.

Trusted (assumed correct):
- The OS kernel, the hardware, the platform random source (getrandom), and the OS keychain or keystore, to the extent its platform documentation describes protection.
- The system TLS trust store, except where the user installs a CA (A2).
- The crates named in project rule 1 and opaque-ke 4 (ADR 0005), as published and correctly implemented. opaque-ke has not been reviewed yet (ADR 0005, open detail 9).
- The master password and the recovery code, for as long as the user keeps them secret.

Untrusted:
- Remote SSH hosts and everything they send.
- Sync servers and storage, the network between Betterm and them, and any server operator, including the holder of a server's OPAQUE setup (A1).
- Third-party dependencies and build inputs, until reviewed and pinned. Any web page, message, or prompt that asks for the master password or recovery code.

## 2. Key hierarchy

Restated because later sections depend on it. Status: Decided (ADR 0002, 0005, 0006, 0009), M1 and M2; the SSH slice derives none of these keys. A server account takes its Wrap Key from the OPAQUE export key. A folder vault derives its Wrap Key from Argon2id directly. Nothing the server receives can log in or unwrap the Vault Key (ADR 0005).

| Key or secret | Derived from | Held where | Leaves the device |
|---|---|---|---|
| OPAQUE export key | OPAQUE login or registration, with Argon2id as the stretching function | Memory, for one derivation, then zeroized | Never |
| Wrap Key (32 B) | Server account: HKDF-SHA256(export key, "betterm/wrap", no salt). Folder vault: Argon2id(password, header salt, pinned parameters) | Memory during unlock | Never |
| Vault Key (32 B) | Random, at vault creation and at each rotation (key epoch) | Memory while unlocked; wrapped in the header and in the local cache | Only as wrapped copies |
| Local Unlock Key | Argon2id(password, device salt, local parameters) | Memory during unlock | Never |
| Device salt (at least 16 B) | Random, once per device | OS keychain | Never |
| Recovery Key (32 B) | Random, at vault creation; replaced by rotation | Shown once as a code; kept by the user | Never |
| RecoveryAuthKey (32 B) | HKDF-SHA256(Recovery Key, "betterm/recovery-auth") | Client, during recovery and rotation | Over TLS; the server keeps a salted SHA-256 only |
| Manifest key (32 B) | HKDF-SHA256(Vault Key, "betterm/manifest") | Memory while unlocked | Never |
| Header MAC key (32 B) | HKDF-SHA256(Vault Key, "betterm/header") | Memory while unlocked | Never |
| Session token (256 bit) | Random, at login | Client | Over TLS; the server keeps a SHA-256 hash only |
| Step-up token (256 bit) | Random, at POST /v1/account/step-up/finish, for one action and one account | Client, until the final commit of that action | Over TLS; the server keeps a SHA-256 hash only |

Decided (ADR 0002, M1): items are encrypted directly under the Vault Key with XChaCha20-Poly1305 and a random 24-byte nonce. There are no per-item keys (ADR 0002). Record AAD is in ADR 0007, wrap AAD in ADR 0006, and manifest AAD in ADR 0007. A password change does not change the Vault Key (ADR 0006). header_revision counts every header write. header_format_version changes only when the format changes. key_epoch changes only in a rotation (ADR 0005, ADR 0006). All integers in AAD, manifests and headers are fixed-width and big-endian (ADR 0007). The header MAC covers vault_id, header_format_version, header_revision, key_epoch, kdf_id, m, t, p, salt, the password wrap and the recovery wrap (7.4). The server's stored verifier for RecoveryAuthKey stays out of the MAC.

## 3. Assets

Ranked by impact of exposure or modification.

1. **SSH private keys and their passphrases.** Direct access to remote systems. Keys are often reused across hosts, and rotation means changing every host that trusts them.
2. **Host and identity passwords.** Same impact class as keys. Reuse across hosts is common.
3. **Known hosts.** Integrity matters more than confidentiality: a tampered entry lets an attacker impersonate a host silently on every later connection.
4. **Host inventory** (host names, addresses, ports, user names, groups, tags). Maps infrastructure and makes targeting easier.
5. **Snippets and command history.** Often contain secrets pasted into commands, and reveal operating procedures. Snippets arrive in v0.2.
6. **Session output** (scrollback, listings, transfer logs). Often contains secrets printed by remote commands. Ranked last because it is the most transient.

Root material unlocks all of the above: the master password, the Vault Key and the Recovery Key, and, while in use, the OPAQUE export key and the Wrap Key. The local cache and its device salt are root material for one device. Server setup material is root material for its operator: the OPAQUE OPRF seed and server key pair. Losing it locks out every account on that server, and leaking it enables offline guessing for every account (A1, I41).

Session output must not be written to disk in v0.1 (Planned M1). The SSH slice holds hosts and secrets in memory only, writes no files, caps scrollback at 10,000 lines, and disposes its terminal when the pane unmounts (Implemented, SSH slice). When no keychain or keystore is available, the local unlock cache is disabled and the master password is required at every launch (Decided ADR 0005, M1). Betterm must never write a plaintext copy of the Vault Key (Planned M1).

## 4. Trust boundaries

```mermaid
flowchart LR
  subgraph TB1["Device: user session (TB1)"]
    HU["Human: master password, recovery code"]
    subgraph CORE["betterm-core process"]
      KEYS["Vault Key, Wrap Key, export key (memory only)"]
      PROTO["betterm-ssh, betterm-sftp"]
      LOCAL["Planned M1: encrypted local store, wrapped unlock cache"]
    end
    subgraph WV["Webview (TB2)"]
      UI["React UI, xterm.js"]
    end
    KC["OS keychain or keystore (TB3, Planned M1): device salt"]
    SAME["Other processes of the same user (TB4)"]
  end
  REM["Remote SSH hosts (TB5)"]
  SYNC["Sync server or storage (TB6)"]
  BUILD["Build pipeline and dependencies (TB7)"]

  HU --> UI
  UI -->|"IPC allowlist"| CORE
  CORE --> KC
  CORE --> LOCAL
  PROTO -->|"SSH, host key verified"| REM
  CORE -->|"HTTPS: OPAQUE messages, ciphertext only"| SYNC
  BUILD -.->|"source, lockfiles, artifacts"| CORE
  SAME -.->|"same-user attack surface"| CORE
```

| Boundary | What crosses it | Rule |
|---|---|---|
| TB1 Device user session | Human input, files | Planned (M1): files are ciphertext at rest. The OS does not separate same-user processes (TB4) |
| TB2 Webview to core | IPC commands and events | The only path. Core validates every argument (I21, Planned M1 in full). Planned (M1): the master password and recovery code cross once, as input; their JavaScript strings cannot be wiped. The SSH slice sends host passwords and key text this way (section 9) |
| TB3 Keychain | Device salt for the local unlock cache (Planned M1) | Platform protection, with access controls per platform |
| TB4 Same-user processes | Anything in TB1 | Not separated by the OS for memory; see A6 |
| TB5 Remote SSH hosts | Terminal bytes, SFTP data, host keys | Hostile input. Host key verified before authentication |
| TB6 Sync transport and storage | Ciphertext, wraps, manifests, OPAQUE messages, RecoveryAuthKey | No plaintext item data and no value that can log in or unwrap the Vault Key. Integrity from AEAD, the header MAC and the manifest |
| TB7 Build and distribution | Source, lockfiles, artifacts | Pinned and checked in CI to the extent A8 states |

## 5. Adversary summary

| ID | Adversary | Main defense | Main residual risk |
|---|---|---|---|
| A1 | Malicious or compromised sync server operator | OPAQUE; sealed records; client-side parameter limits (Decided ADR 0005, 0009) | Offline guessing by an operator who holds the OPRF seed; fake registration at signup; denial of service; metadata |
| A2 | Network attacker on sync transport | HTTPS and HSTS; OPAQUE; idempotent writes (Decided ADR 0008, 0005) | Metadata; availability; session tokens captured if TLS is broken |
| A3 | Reader of sync storage | Random record IDs; item_id and item_type inside the AEAD payload (Decided ADR 0007) | Metadata; folder header as offline oracle (A10) |
| A4 | Tamperer or rollback actor on sync data | Acceptance rule; repeated-field checks; header MAC; manifest and header marks (Decided ADR 0006, 0007) | Fresh-device rollback; omission after the last manifest; resettable local marks; records held as PENDING |
| A5 | Thief of a device, locked or unlocked | Encryption at rest; keychain device salt; lock zeroizes (Planned M1) | Weak password against the cache file; unlocked device; SSH sessions survive lock in v0.1 |
| A6 | Malware running as the same OS user | Core dumps off; per-operation secret decryption (Planned M1; Decided ADR 0009) | Not preventable in user space |
| A7 | Malicious remote host or SSH MITM | Host key pinning and hard block; path and output rules (Decided ARCHITECTURE 5.2) | First-connect trust; parser bugs |
| A8 | Compromised dependency or build pipeline | Locked crates; --locked and cargo-deny (Planned M0) | Malicious update before detection; no release signing yet |
| A9 | Phisher | Native-only entry (Planned M1); OPAQUE gives a fake login nothing to test | A password entered into a fake registration; trojaned builds |
| A10 | Offline brute-forcer | Argon2id floor and ceiling (Decided ADR 0009, M1) | Weak master passwords |
| A11 | Shoulder surfer | Masked entry; code shown once (Planned M1; Decided ADR 0006) | Cameras; screen recording; printed code |
| A12 | Holder of a session token | Session lifetimes; revoke on password change; step-up for sensitive actions and every header write (Decided ADR 0005, M2) | Quota fill; a phished password, which yields a step-up token (ADR 0008) |

## 6. Adversaries in detail

Each entry gives capability, mitigations with their labels, and residual risk, with what is out of scope at the end. Invariant references (I1 to I50) point to section 8.

### A1. Malicious or compromised sync server operator

- **Capability.** Full access to the server, its database, logs and traffic, and to its OPAQUE setup (the OPRF seed and server key pair). The server learns the normalized identifier, IP addresses, timing, login outcomes, OPAQUE messages (the registration record and the blinded value at each login), header and record ciphertext, sizes, record counts, and the record_id, revision, parents and key_epoch of every record. It does not learn item_id or item_type, which are inside the encrypted payload (ADR 0007). It never receives the password, the export key, the Wrap Key, the Vault Key or the Recovery Key.
- **Mitigations.** The server must never receive a value that can log in or unwrap the header (Decided ADR 0005, M2; I1, I2). Records are AEAD-sealed, so a tampered record fails (Decided ADR 0007, M1; I4). Clients must refuse KDF parameters outside the limits (Decided ADR 0009, M1; I5). betterm-server must not depend on betterm-vault; its dependencies are betterm-sync, betterm-crypto and betterm-secret (Planned M0; I40). The operator cannot forge a manifest, and it cannot hide a head that a verified manifest lists: the device reports the item as an Integrity error after 24 hours of retries (Decided ADR 0007, M1; I26).
- **Residual (largest risk for the hosted instance).**
  - Offline guessing. The server does not learn the password. An operator who holds the OPRF seed and a stored registration record or header can still test guesses offline, at one OPRF evaluation and one Argon2id run per guess at the OPAQUE stretching set (ADR 0005; Proposed, A10). A database leak alone is not enough, because the seed is not in the database (I41). The operator is not stopped. Impact is bounded by password strength and the stretching cost.
  - Fake registration at signup. The operator chooses the server public key that a new client receives. The client pins the first key it sees over TLS (Planned M2; ADR 0005). Pinning stops later substitution. It does not stop an operator that served the first response, and no out-of-band check exists in v0.1 (section 10).
  - Denial of service (refusing, deleting or withholding data; the local vault still works offline, I35) and metadata (7.5). Out of scope: a compromised client colluding with the server, and traffic analysis beyond what the server sees. For self-hosted instances the operator is the user, so this applies only where the user runs the server on infrastructure they do not control.

### A2. Network attacker on the sync transport

- **Capability.** Observe, drop, modify and replay traffic. Full interception if a rogue CA is trusted or a proxy terminates TLS.
- **Mitigations.** HTTPS only, and the server must refuse a non-loopback bind without TLS (the refusal is Implemented (M0); TLS is Decided ADR 0008, M2; I39). HSTS when the server serves TLS (7.6). Responses that carry OPAQUE messages, recovery values, session tokens or step-up tokens use Cache-Control: no-store (Decided ADR 0008, M2). An interceptor sees OPRF-blinded values, which reveal nothing about the password on their own (Decided ADR 0005, M2). A replayed record write returns Identical and changes nothing (Decided ADR 0007, M1). Certificate validation must have no disable switch, and a private CA must be an explicit bundle (Planned M2).
- **Residual.** Metadata and availability. An interceptor that breaks TLS can capture a session token and use it until it expires or is revoked (A12). A captured step-up token works for one action within its 5 minutes. TLS public-key pinning for the official endpoint is open (section 10). Out of scope: hiding the user's network identity from the operator.

### A3. Reader of sync storage

- **Capability.** Read access to the bucket, folder or backup: a leaked bucket, a public folder, or a peer in a shared folder (Syncthing, Dropbox, iCloud Drive). Sees every object, file name, size, timestamp and the header.
- **Mitigations.** Record file names are random record IDs. item_id and item_type are inside the AEAD payload, and every record, header and manifest is AEAD ciphertext (Decided ADR 0007, M1). Writes go under a temporary name and move into place without replacing a file, and a file that does not parse is reported and ignored (Decided ADR 0007, M1). S3 storage must use a private bucket, blocked public access, least-privilege credentials and versioning (Planned, after M2).
- **Residual.** Metadata (7.5). In a folder vault, the password wrap is an offline oracle for the password, at the header's parameters (A10). File names reveal the header revision, the manifest sequence and a per-device writer identifier. Old objects persist in storage histories (section 9). Out of scope: who the user shares a folder with.

### A4. Tamperer or rollback actor on sync data

- **Capability.** Write access to storage or the server: A1 with write access, a storage writer, or a network attacker who can write to a shared folder.
- **Mitigations.** Modified ciphertext fails AEAD or the repeated-field check, and the record is quarantined, not applied (Decided ADR 0007, M1; I4). A record_id seen with different bytes is rejected (I24). Heads are computed over verified current-epoch records the device holds, so an older record cannot replace a newer head (I24). A manifest or header below the device's high-water mark is RollbackDetected (I25). A head that a verified manifest lists and the backend omits is PENDING for up to 24 hours, then an Integrity error (I26). A header whose MAC fails is not applied (Decided ADR 0006, M1; I49). A record or manifest with a key_epoch above the header's is PENDING and is not an error (Decided ADR 0007, M1; I50). A folder vault's parameters are pinned at first unlock (Decided ADR 0005, M1).
- **Residual.** A fresh device, or one whose local state was wiped, has no high-water marks and cannot detect rollback to an older valid snapshot. Records written after the last manifest can be hidden (section 9). A tamperer who can write storage can add records with a higher key_epoch. They stay PENDING, raise no error and count against the quota; once that epoch commits, they fail AEAD and become Integrity errors. An attacker who can write the local store can reset the marks (ADR 0007, open detail 15). A new device trusts the first folder header it sees (A10). Out of scope: disclosure of plaintext (A1, A3).

### A5. Thief of a device, locked or unlocked

- **Capability.** Physical possession of the device.
- **Mitigations.** Nothing plaintext reaches disk (I6; Planned M1). The local unlock cache is the Vault Key wrapped under a key derived from the password and a keychain-held device salt, in a file that never syncs (Decided ADR 0005, M1). The cache is disabled when no keychain exists (Decided ADR 0005, M1). The master password is required at every unlock; the cache only removes the server round trip (Decided ADR 0005, M1; I35). Lock zeroizes the Vault Key, the Wrap Key, the Local Unlock Key and the Manifest Key (Planned M1; I7). The user guide must require full-disk encryption, and the app must warn when it can detect that it is off (Planned M1). Idle, sleep and screen-lock triggers must lock the vault (Planned M1; the idle timeout is open, section 10).
- **Residual.** A weak master password falls to offline guessing against the cache file once the thief also has the device salt (A10). An unlocked device is compromised. In v0.1, locking the vault does not close open SSH sessions, because their authentication is already complete. A v0.2 setting may close them (ARCHITECTURE 5.1). Betterm has no remote wipe, and the server cannot revoke a Vault Key that a device holds. Response: rotate the Vault Key (7.7) and rotate passwords and keys on remote hosts. A password change alone is not containment (ADR 0006). Out of scope: cold-boot, DMA and firmware attacks.

### A6. Malware running as the same OS user

- **Capability.** Read and write user files; read memory of same-user processes where the OS allows it; keylog; inject input into windows; use the ssh-agent socket.
- **Mitigations (reduce exposure; do not prevent it).** Release builds must disable core dumps and devtools, and on Linux the core process must be non-dumpable (Planned M1; I33). Secrets are decrypted per operation and zeroized after use (Decided ADR 0009, M1). SSH private keys must be dropped and zeroized when authentication completes (Planned M1). There must be no local TCP listener; IPC is in-process (Planned M1). Betterm must not add keys to ssh-agent by default (Planned M1).
- **Residual.** While unlocked, same-user malware can read process memory where the platform allows it, capture the master password, and inject terminal input. Keys loaded in ssh-agent are usable by any same-user process. Out of scope: kernel compromise and sandbox escapes.

### A7. Malicious or compromised remote host, and SSH network attacker

- **Capability.** Arbitrary bytes on terminal and SFTP channels, arbitrary file names and contents, and any host key it presents. It receives every password sent to it and every command typed in its session.
- **Mitigations.** Host keys are verified before authentication against a known-hosts store. The SSH slice keeps that store in memory, and an unknown key needs confirmation that shows the SHA-256 fingerprint (Implemented, SSH slice; I11, I12). A changed key is a hard block, and a key of a different algorithm for a known host counts as changed (Implemented, SSH slice). The vault-backed store and the reset flow are Decided (ARCHITECTURE 5.2), M1. No setting, environment variable or build feature may bypass verification (Planned M1; I10). Legacy algorithms must be disabled, and a per-host opt-in must be visible and logged (Planned M1). Terminal and paste rules are in 7.1 (I13 to I15). SFTP names and paths follow I16 to I18 (Planned M1). Library code must not panic on input (Planned M0; I42). Port forwards must bind to 127.0.0.1 by default and show the bind address before opening (Planned M2).
- **Residual.** First-connect trust is a user decision, and users click through prompts. A malicious host sees every typed secret and command. Parser bugs in xterm.js, russh or russh-sftp can be triggered by hostile input (A8 covers patching). Out of scope: whether a given host is trustworthy, and what the user runs on it.

### A8. Compromised dependency or build pipeline

- **Capability.** Publish a malicious crate or npm package, take over a maintainer account, compromise CI, or alter a package-manager manifest.
- **Mitigations.**
  - Only the crates that project rule 1 lists handle key material: opaque-ke, argon2, secrecy, hmac, zeroize, and the RustCrypto crates in use (chacha20poly1305, hkdf, sha2, getrandom). Project rule 1 lists these crates, and the change that adds hmac adds it to that list (ADR 0008). A new dependency needs a written justification in its change (Decided, project rules 1 and 8, ongoing). opaque-ke 4 needs a review of maintenance, audit history and zeroization before it is added (Planned M2; ADR 0005, open detail 9).
  - Implemented (M0): the workspace pins argon2 0.5.3 (ADR 0009). The locked argon2 must equal the version opaque-ke 4.0.1 uses, which is 0.5.3 (Planned M1; ADR 0005, open detail 11).
  - Implemented (M0): every crate inherits the workspace lint that forbids unsafe code.
  - Planned (M0): ci.yml must run format, clippy with warnings denied, tests, the dependency-rule check, cargo-deny for advisories, licenses and sources, and an MSRV build on Rust 1.85. Format, the dependency-rule check and cargo-deny run on Linux; clippy and tests run on Linux, macOS and Windows; the MSRV build runs on Linux. Every cargo command that accepts --locked uses it; cargo fmt does not accept it. The jobs count as Implemented only after their first green run. None has run, because the repository has no commits.
  - Planned (M0): action references use major tags, and pinning to commit SHAs follows where gh can resolve them. npm ci and audit are Planned (M1). The server image's digest-pinned base and non-root user are Planned (M2). Release signing, checksums and a protected release environment are not defined, and no release job exists (section 9).
- **Residual.** A malicious update to a trusted dependency before detection. Compromise of a maintainer of a widely used crate. Reproducible builds are not a v0.1 guarantee. Rust std and the system webview are external. Out of scope: compromise of the user's own OS or toolchain.

### A9. Phisher

- **Capability.** Gets the user to enter the master password or recovery code into a fake page, fake app or fake server, or to install a trojaned build.
- **Mitigations.** The master password and recovery code must be entered only in the native app (Planned M1), and no betterm-server route may render a form that accepts them (I38). Unlock and login must show the sync server host, and changing it must need confirmation (Planned M2). Documentation must state that Betterm never asks for the master password or recovery code (Planned M1). The only reset path is the recovery code, and there is no email reset (Decided ADR 0006, M2).
- **Residual.** A password typed into a fake login gives that server a blinded value and nothing it can test a guess against (ADR 0005). A user who creates an account on a fake server gives that server a registration record, and the operator of that server then has the offline oracle described in A1. Trojaned installers are a supply chain risk (A8). Out of scope: phishing of the user's email or platform accounts.

### A10. Offline brute-forcer

- **Capability.** Holds the vault file, a folder header, the local cache file with the device salt, or a server's registration record or header together with its OPRF seed. Each guess costs one Argon2id run at the relevant parameters, plus an AEAD trial and, for server accounts, one OPRF evaluation.
- **Mitigations.** Argon2id floor m >= 64 MiB, t >= 3, p >= 1; ceiling m <= 1 GiB, t <= 10, p <= 16; salt at least 16 bytes. Values outside these limits are rejected before allocation (Decided ADR 0009, M1; I5). Desktop default m = 128 MiB, t = 3, p = 4; mobile default m = 64 MiB, t = 3, p = 2, both tuned by benchmark in M1 (Decided ADR 0009, M1). The OPAQUE stretching set is m = 64 MiB, t = 3, p = 2, compiled into the client and never supplied by the server. Its status is Proposed (ADR 0005, open detail 3): it must be confirmed before M2 ships, with the phone check before v0.3. The recovery code is 256 random bits and cannot be guessed (Decided ADR 0006, M1). A master password strength check must be in place (Planned M1; the threshold is open, section 10).
- **Residual.** Weak or reused passwords; users who ignore the strength warning; specialized hardware, which lowers cost per guess but not the memory-hardness cost. Parameters need review at least yearly. The OPAQUE stretching set cannot change without a migration (ADR 0005). Out of scope: a device-bound second secret (pepper or hardware-bound key). It was considered and not adopted in v0.1, because it adds a secret that must move between devices and complicates recovery. Revisit if the threat changes.

### A11. Shoulder surfer or observer

- **Capability.** Sees the screen or keyboard during entry, or records the screen.
- **Mitigations.** Password and master-password fields must be masked, and reveal must need an explicit action and hide after a timeout (Planned M1). The recovery code is shown once with a warning and is not logged, stored or auto-copied (Decided ADR 0006, M1). Passwords must never appear in host lists, logs or notifications (Planned M1). Auto-lock (A5). Optional window content protection where the platform supports it (Planned M1).
- **Residual.** Cameras, privileged capture tools, and same-user malware (A6). The explicit Copy and Print actions for the recovery code put it on the clipboard (7.2 applies) or on paper (outside Betterm's control). Out of scope: keystroke acoustics and coercion.

### A12. Holder of a session token

- **Capability.** A stolen or leaked session token, used against the API until it expires or is revoked. It can read every ciphertext of the account and write records. It can attempt the routes that need a step-up token, and those attempts fail without one.
- **Mitigations.** Tokens are 256 random bits and are stored as hashes only. The idle lifetime is 7 days and the absolute lifetime 30 days. Revoke-all, password change and account deletion revoke every session (Decided ADR 0005, M2; I44).
  - Step-up (Decided ADR 0005, ADR 0008, M2; I46). Four actions, each bound to one account: password_change (POST /v1/account/password/registration, and the PUT /v1/vault/header commit that carries a new password wrap from a staged registration), header_write (any other PUT /v1/vault/header), recovery_auth_change (the PUT /v1/vault/header commit of a rotation, which stores a new RecoveryAuthKey) and account_delete (DELETE /v1/account). A token is issued by POST /v1/account/step-up/finish for one action, is valid for 5 minutes, and is consumed by the final commit of that action. The client runs the step-up immediately before that commit request. A token for one action cannot authorize another. A stolen session token therefore cannot change the password, write a header, change the recovery authentication or delete the account. The header MAC also means a token holder cannot write a header that a device accepts (Decided ADR 0006, M1; I49). POST /v1/account/recovery/reset/registration and POST /v1/account/recovery/reset are authenticated by RecoveryAuthKey, take no step-up token, change the password slot and the OPAQUE registration, and revoke all sessions. This is the one exception to the step-up rule (7.7). Neither takes a session, because a user who lost the password cannot complete an OPAQUE login.
- **Residual.** Quota fill: a token holder can write 4 KiB records until the headroom pool is full. Legitimate writes then fail with QuotaExceeded, and rotation is refused (7.4; section 9). Password phishing: a step-up token needs the password, so a phished password yields a step-up token for one action, as any password use does (ADR 0008). Out of scope: theft of the device that holds the token, beyond A5.

## 7. Controls by topic

### 7.1 Terminal output, OSC 52, and paste

Status: Planned (M1) for every control in this section.

- OSC 52 clipboard writes must be off by default, enabled per host, capped at 4 KiB per payload, and shown with a tab indicator. OSC 52 reads must never be answered under any setting, because a read would hand the clipboard to a remote host.
- Title reporting (CSI 20 t and CSI 21 t) must be disabled. OSC 0 and OSC 2 set the tab label as plain text. Responses to the host must be limited to protocol-required replies such as cursor position reports.
- OSC 8 hyperlinks must show their target. Opening needs a click, and only http and https may open.
- ESC [ 2 0 1 ~ must be removed from pasted data before bracketed-paste markers are added. A multi-line paste into a shell not in bracketed-paste mode must need confirmation. Core buffering of remote output must be bounded.

### 7.2 Clipboard

Status: Planned (M1) for every control in this section.

- Secrets are copied only on explicit action, never on connect or display. Auto-clear runs after 30 seconds by default and clears only if the clipboard still holds Betterm's value, compared by a hash held in memory (I32).
- Copies must be marked sensitive where the platform supports it: Windows ExcludeClipboardContentFromMonitorProcessing and CanIncludeInClipboardHistory set to 0; macOS org.nspasteboard.ConcealedType and org.nspasteboard.TransientType. Only core writes the clipboard, and the webview has no clipboard read permission. The SSH slice is an exception: its webview copies a host address with `navigator.clipboard`, which is not a secret. Residual: same-user processes can read the clipboard (always on X11; Wayland restricts this unevenly). Clipboard history and cloud clipboard sync keep copies that clearing does not reach. The destination application keeps whatever was pasted.

### 7.3 Memory handling and zeroization

- Implemented (M0): the key types zeroize on drop, implement no Clone, Copy, Display or Serialize, and print no key bytes in Debug. SecretString and SecretBytes, in betterm-secret, have the same properties. betterm-secret has no internal dependency. Its external dependencies are limited to zeroize and secrecy (ADR 0001, ADR 0009). The SSH slice uses them for host passwords, key text, passphrases and terminal input (Implemented, SSH slice).
- Implemented (SSH slice): betterm-ssh takes private key bytes as SecretBytes, and betterm-core makes a fresh SecretBytes copy for each login, which the connection drops when authentication ends. Planned (M1): the vault supplies these bytes, and its copies are zeroized on lock.
- Decided (ADR 0009, M1): secret fields are decrypted per operation and zeroized after use, and the in-memory index holds only non-secret fields. betterm-vault model structs must not derive Debug over a secret field.
- Planned (M1): the webview holds the master password and recovery code only for the moment of input, and the form clears its input on submit. Reveal is an explicit core-to-webview command that auto-hides (I22). Zeroization clears the final buffer only. It does not clear stack copies, Vec or String reallocations, swapped pages, hibernation images, buffers inside russh and the IPC layer, or the keychain library. Memory locking is not used in v0.1 (ADR 0009, open detail 4).

### 7.4 Sync integrity, rollback, forks, and deletion

- **Records (Decided ADR 0007, M1).** Records are immutable. The plaintext envelope holds record_id (16 random bytes), revision (u64), parents, key_epoch (u32), envelope_version (u16), nonce and ciphertext. The AEAD AAD is vault_id || key_epoch || envelope_version || record_id || revision, so a backend cannot relabel a record. The encrypted payload holds item_id and item_type, and it repeats record_id, revision and parents. After decryption, each repeated field must equal its envelope field, and a difference is an Integrity error (I4). item_id and item_type have no envelope field, so the payload is their only source. No rule reads the revision number (project rule 12).
- **Acceptance (Decided ADR 0007, M1).** Every backend applies one rule. An absent record_id is stored. Identical bytes succeed. Different bytes are an Integrity error, and nothing is overwritten (I24). Outboxes keep the exact bytes, so retries are idempotent. A backend that cannot make the create atomic keeps the SHA-256 digest of each accepted record, and a later read with different bytes is an Integrity error.
- **Verification and epochs (Decided ADR 0007, ADR 0006; M1 folder, M2 server).** Compared with the header's key_epoch: (a) a record or manifest with a higher key_epoch is PENDING. It is kept, it changes no item state, and it takes no part in heads or manifest checks. (b) A record or manifest with a lower key_epoch is superseded history. It is kept, it is not used for heads, and it is neither PENDING nor an Integrity error. (c) A head that the current manifest lists with a key_epoch different from the header's counts as PENDING under the 24-hour rule for missing heads below, then becomes an Integrity error. The current manifest lists only heads of the current epoch. Rotation writes epoch N+1 data first and commits the header last, so a device applies N+1 data only after the commit (I50).
- **Heads and forks (Decided ADR 0007, M1).** A head is a verified current-epoch record that no other verified current-epoch record lists as a parent. Equal canonical bodies resolve automatically. Different bodies need the user's choice, which writes one resolution record whose parents are all heads. A fork never creates an item, and every head stays in immutable history (I27).
- **Missing heads and references (Decided ADR 0007, M1).** A head or parent that a verified record or manifest names and the device does not hold is PENDING, not an error. The device retries with exponential backoff. After 24 hours from the first pass that found it missing, the item gets an Integrity error, and the other items continue (I26). The server backend never produces this state.
- **Tombstones (Decided ADR 0007, M1).** A delete is an encrypted Tombstone whose parents are all heads. An edit made without seeing the delete forms a fork, so neither a delete nor an edit silently wins. In v0.1 the choices for a deleted-versus-edited fork are Keep edited and Delete. No restore action exists (DESIGN 5.14). Tombstones are never removed in v0.1 (I28).
- **Manifest (Decided ADR 0007, M1 folder, M2 server).** One encrypted manifest per vault version, keyed by HKDF-SHA256 from the Vault Key with info "betterm/manifest". Its AAD is vault_id || key_epoch || "manifest" || sequence. Its body lists each item's item_id and sorted head record_ids. Storage sees neither, and the body carries no deletion status. A manifest whose key_epoch is above the header's is PENDING, and one below it is superseded history. One sequence counter runs across all epochs and is never reset. A manifest's sequence moves a device's mark only when the manifest verifies and its key_epoch equals the header's.
- **Rollback and omission (Decided ADR 0007, M1).** A rollback below a high-water mark is RollbackDetected, and nothing from it is applied (I25). A head that a verified manifest lists and the backend omits is PENDING for up to 24 hours, then an Integrity error for that item, which is not deleted locally (I26). Marks move only after verification. The user may accept an older state explicitly. That acceptance is logged and is never automatic. Not detected (known gap): records written after the last manifest and hidden by the backend, a fresh device served a consistent older state, and any rollback after local marks are reset (section 9).
- **Header (Decided ADR 0005, ADR 0006, ADR 0007; M1 folder, M2 server).** header_revision (u64) increases on every header write, including a password change. It is the If-Match value and the rollback mark. header_format_version (u32) changes only when the format changes, and each wrap binds it in its AAD. A password change replaces only the password wrap, and the recovery wrap stays decryptable. The header MAC is HMAC-SHA256 under the header MAC key, over vault_id, header_format_version, header_revision, key_epoch, kdf_id, m, t, p, salt, the password wrap and the recovery wrap, in the byte encoding that ADR 0006 fixes (open detail 3). The server's stored verifier for RecoveryAuthKey stays out of the MAC. A device checks the MAC only after it has unwrapped the Vault Key with a path it holds. If the header's key_epoch is higher than the device's local epoch, the device deletes its local unlock cache, asks for the master password, unwraps with the password wrap (or the recovery wrap on the recovery path), and only then verifies the MAC under the new Vault Key. Until that succeeds, the header is not applied and sync is PENDING. A device never verifies a MAC with a key from an older epoch. The recovery response returns the full header, so a client that unwraps with the recovery wrap can verify the MAC. A header whose MAC does not verify is not applied and is reported (I49). Every PUT /v1/vault/header needs a step-up token for the action the write needs (I46). PreconditionFailed covers a stale header_revision and a stale manifest sequence. The sync error variants and their client actions are in ADR 0007, and no error is revision-based (project rule 12). When two header writes race (possible on a backend without conditional writes), the client refuses writes, reports the fork and asks for the master password. The password selects the candidates: the headers whose password slot unwraps with it and whose header MAC verifies after that unwrap. If no header is a candidate, the password opens nothing and nothing is archived. Among the candidates, the header with the higher header_revision wins, and when two candidates have the same header_revision, the header whose writer identifier sorts higher wins. The other candidates are archived under headers/archive/ with their own names, and headers that are not candidates are kept as they are and reported to the user. The user re-applies a lost password change or rotation by hand (ARCHITECTURE section 14).
- **Backends (Decided ADR 0007, M1 folder; M2 server).** conditional_writes is true for the server and false for folder and S3 backends. Without it, two manifests with one sequence can both persist, and the next writer continues from the highest verified manifest sequence plus one. Folder file names carry a random per-device writer identifier: 128 random bits, created once by each device and kept in its local state.
- **Quota and headroom (Decided ADR 0007, M2).** 64 MiB per account by default, configurable. The quota counts stored bytes, including envelope fields. A shared 1 MiB headroom pool sits above the quota. Any write of at most 4 KiB may draw on it until it is full: a record, a tombstone, a rotation copy or a header. The server cannot tell record types apart, so the pool is not limited to tombstones. This is a recorded fairness trade-off, not a security control (ADR 0007). A manifest above 4 KiB never draws on the pool. Compaction is out of v0.1 (section 9).

### 7.5 Metadata leakage and padding

- **Visible to the server or storage (Decided ADR 0007, M1).** vault_id; record_id; key_epoch and envelope_version of each record; revision, which counts edits along one chain and is not an item count; parents; ciphertext length; record count; the number of items as grouped by parent links; the manifest's key_epoch, sequence and size; header size and header_revision; sync timing; IP addresses; device identifiers; and the account identifier. Folder file names add the header revision, the manifest sequence and a per-device writer identifier. key_epoch shows how many rotations have happened, though not what they changed.
- **Hidden (Decided ADR 0007, M1).** item_id and item_type, which are inside the encrypted payload; item content; deletion status; the manifest body; and the Vault Key and Recovery Key, which never leave the device.
- **Padding (Decided ADR 0007).** No padding is decided. Records are not padded, so ciphertext length shows the approximate payload size (section 10, item 8).
- **Timing (Planned M1).** Edits must coalesce, and there must be no sync per keystroke (ARCHITECTURE 5.4).

### 7.6 Transport, account enumeration, rate limits, and quotas

Status: Decided (ADR 0008, M2) for every control in this section, unless marked.

- HTTPS only, with TLS 1.2 as the minimum and no legacy cipher suites. With TLS on, HSTS must be sent as max-age=31536000, without includeSubDomains or preload. The server must send no CORS headers. Responses that carry OPAQUE messages, recovery values, session tokens or step-up tokens must use Cache-Control: no-store. The server must refuse a non-loopback bind without TLS, unless BETTERM_ALLOW_INSECURE_HTTP=1 is set, and must then log a warning (I39). The refusal, the flag and the warning are Implemented (M0); TLS is Decided (ADR 0008, M2).
- Identifiers are normalized (NFC, trimmed, lowercase), sent in request bodies, and never logged in plaintext. Counters and throttle records are keyed by id_hash = HMAC-SHA256(server_key, identifier). The accounts table still holds identifiers.
- Prelogin, login, recovery and registration must answer known and unknown identifiers with the same status, headers, body shape and timing bucket, including 429 responses (I36). Unknown identifiers take the RFC 9807 path for a missing record. Prelogin returns no KDF parameters, because the client has them compiled in (ADR 0005).
- Throttling counts failed attempts only, keyed by (client IP, id_hash), with a delay of min(2^(n-1) seconds, 900 seconds) after n failures. No counter keyed by the identifier alone may refuse a valid login. A valid login from an IP that failed recently for the same identifier can wait for that pair's delay.
- The client IP is the socket peer, unless the peer is in trusted_proxies (empty by default). Then it is the rightmost X-Forwarded-For address that is not trusted. Forwarded and X-Real-IP are ignored.
- Registration has three modes. Closed is the default and returns a fixed 403 for every request. Invite mode needs a single-use invite code and sends no email. Open mode requires outgoing email, and the server refuses to start in open mode without it (I47). The hosted instance runs open mode, and an account exists only after its email is verified (I48).
- Registration oracle. The response is identical for taken and free identifiers, and both paths take the same time, because email is queued. In open mode, a taken identifier sends its owner a notice, at most once per identifier per 24 hours, and creates nothing. In invite mode, an invite is consumed by any valid use of it, whether the identifier is taken or free, so the registration response reveals nothing about the identifier.
- Global caps, set in configuration: maximum accounts, account creations per IP per day, and a general per-IP request limit on unauthenticated endpoints (Decided ADR 0008, M2). GET /v1/health returns {"status":"ok"} and nothing else, with no version in unauthenticated responses. Implemented (M0). The numeric values (100 ms timing grid, delay base, pending-registration expiry) are checked in M2 (ADR 0008, open detail 1).
- Residual: distributed online guessing, denial of service, counter growth, trusted-proxy misconfiguration, and email abuse. The timing bucket reduces the timing signal; it is measured, not proven.

### 7.7 Recovery code

Status: Decided (ADR 0006, M1 for folder vaults; M2 for server accounts).

- Format and display: Decided (ADR 0006, M1). 32 random bytes followed by the first 3 bytes of SHA-256 of the key, encoded as RFC 4648 Base32 without padding. The result is 56 characters in 14 groups of 4, checked locally before any request. The code is shown once at vault creation by the native app. Betterm stores it in no form and never sends it. There is no re-display, because nothing stores the code. A lost code is replaced only by rotation.
- Recovery wrap: the Vault Key is wrapped under the Recovery Key with XChaCha20-Poly1305. The AAD is vault_id || "recovery" || header_format_version, as stored with the wrap. A password change does not touch this wrap.
- Recovery authentication and endpoint (server accounts, M2): RecoveryAuthKey = HKDF-SHA256(Recovery Key, "betterm/recovery-auth"). The server stores a salted SHA-256 of it and compares in constant time; the fast hash is deliberate, because the code is 256 random bits. POST /v1/account/recovery is the recovery endpoint. It takes the identifier and RecoveryAuthKey, and no password or session. On a match it returns the full header (vault_id, header_format_version, header_revision, key_epoch, the KDF salt and parameters, both wraps and the header MAC), so a client that unwraps with the recovery wrap can verify the MAC. It returns no OPAQUE data and no stored RecoveryAuthKey verifier. Every failure gets the same response as an unknown identifier (I36).
- Restore on a clean profile. A folder vault unwraps with the code, then sets a new password and writes a new header (Planned M1; the M1 exit test for folder vaults). A server account uses two routes: POST /v1/account/recovery/reset/registration runs the registration stages (evaluate, then upload), and POST /v1/account/recovery/reset is the commit, which uses If-Match on header_revision. POST /v1/account/recovery/reset/registration and POST /v1/account/recovery/reset are authenticated by RecoveryAuthKey, take no step-up token, change the password slot and the OPAQUE registration, and revoke all sessions. This is the one exception to the step-up rule (7.10). The commit issues no session (Planned M2; the M2 exit test; ADR 0006, open detail 4; ADR 0008).
- Rotation (regenerating the code; Decided ADR 0006, M1 folder, M2 server). Preconditions: the vault is unlocked, the master password is re-entered, no fork is open, and the quota has room for one copy of the live records. Otherwise rotation fails with QuotaExceeded before the first write. The steps then run in this order. (1) Generate a new Vault Key and a new recovery code. (2) Show the new code and require the user to confirm that it is stored. (3) Upload every item's current state, live or tombstone, as one new record whose parent is its single head, with key_epoch N+1, and upload the new manifest. (4) Commit the header with the new wraps and header_revision + 1. On a server account, the client runs the step-up for the recovery_auth_change action immediately before this request (ADR 0005, ADR 0006). (5) If the commit is stale or fails, re-read the current state, re-encrypt all records under the new Vault Key, upload them and retry the commit, keeping the code already shown. Records from the earlier attempt are not reused. Orphans from failed attempts are garbage-collected later under the quota rules (section 10, item 7). The old key is zeroized after the commit. Until the commit, other devices treat N+1 data as PENDING. After it, they treat N data as superseded history (I50).
- Honest limit (ADR 0006). Copies of old ciphertext held by a backend or backup stay readable with the old key. Rotation protects future writes and the current header. It does not protect history. The rotation help text states this next to the sentence "Creates a new recovery code and re-encrypts the vault. Old codes stop working." A password change is not containment: the Vault Key and its holders keep their access (ADR 0006). Rotation is the containment step.
- Residual: the code is as sensitive as the master password. Whoever holds the code and a copy of the header can read the vault. A reset by the code holder gives full password control. The code crosses the webview (known gap). Copy puts the code on the clipboard, where 7.2 applies. Print puts it on paper, outside Betterm's control (DESIGN 5.2).

### 7.8 Telemetry and network egress

- No telemetry, analytics or usage data by default (Decided ARCHITECTURE 12, M1).
- Crash reporting must be opt-in and off by default. Reports carry the error class, crate-relative stack frames and the version. A redaction filter must remove vault content, host names, file names and registered secret values (Planned M1; I31). The tool is not chosen (ARCHITECTURE question 23).
- The core must connect only to configured SSH hosts, the configured sync endpoint and the crash endpoint if enabled (Planned M1; I30). No update check runs in v0.1, and any future updater must verify signatures.

### 7.9 Webview hardening

Status: Implemented (SSH slice) for the CSP and the capability file below; Planned (M1) for every other control in this section.

- CSP (Implemented, SSH slice; set in `apps/desktop/src-tauri/tauri.conf.json`): `default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; object-src 'none'; base-uri 'none'; frame-src 'none'; form-action 'none'; img-src 'self' data:; connect-src ipc: http://ipc.localhost`. The release policy has no inline script, no eval and no remote origin. The `style-src` entry, with `'unsafe-inline'`, is under review: no decision says whether it is needed. The development policy also allows inline script and a local websocket. The CI check that parses the policy (I19) and the rule that remote content is never inserted as HTML (I20) are Planned (M1).
- Implemented (SSH slice): the main window's capability file grants only window and event defaults, and the shell depends on no shell, HTTP or filesystem plugin. Planned (M1): every command allowlisted (I21; the build script sets no app manifest, and the capability file says app commands need no permission, so no per-command allowlist applies yet), paths only from native file dialogs, devtools disabled in release builds (I33), bundled assets only, and no remote navigation. External links open in the system browser after confirmation, for http and https only.
- Residual: the webview engines (WebKitGTK, WKWebView, WebView2) and xterm.js are third-party. Their fixes depend on OS and dependency updates. The webview also holds the master password and recovery code as JavaScript strings from M1, and host passwords and key text in the SSH slice; these cannot be wiped (known gap, section 9).

### 7.10 Authentication, sessions, and the unlock cache

- **OPAQUE (Decided ADR 0005, M2).** RFC 9807 through opaque-ke 4, with the ristretto255 and SHA-512 ciphersuite and Argon2id as the key stretching function, whose parameters are Proposed (A10). The ciphersuite wrapper and the stretching constants live in betterm-crypto as module constants. betterm-sync carries OPAQUE messages as opaque bytes. Every OPAQUE message travels over HTTPS. The export key becomes the Wrap Key through HKDF-SHA256 with info "betterm/wrap" and no salt. It is zeroized after that derivation and must never be sent, stored or logged (Planned M2). The client pins the server's OPAQUE public key from the first response over TLS, and a later change is a hard error that needs explicit confirmation (Planned M2; ADR 0005, open detail 2).
- **Step-up (Decided ADR 0005, ADR 0008, M2).** A step-up login is an OPAQUE login finish on POST /v1/account/step-up/finish, which takes no session. The client names one of four actions: password_change, header_write, recovery_auth_change or account_delete. It returns a random 256-bit step-up token, stored as its SHA-256 hash. The token is valid for 5 minutes, for one action and one account, and the final commit of that action consumes it (I46). A wrong password on a step-up login counts as a failed attempt under 7.6. A code rotation commits through PUT /v1/vault/header under the recovery_auth_change action, so it needs a step-up token run immediately before the commit request.
- **Sessions (Decided ADR 0005, M2).** A random 256-bit token, stored only as a SHA-256 hash. The idle lifetime is 7 days and is refreshed by use. The absolute lifetime is 30 days. A revoke-all endpoint exists. Password change and account deletion revoke every session and every outstanding step-up token. Deletion needs a session and a step-up token.
- **Password change (Decided ADR 0005, ADR 0006, M2).** The client proves the current password with a step-up login for password_change, whose export key opens the current password wrap. It then runs the registration in two stages on POST /v1/account/password/registration (evaluate, then upload), with the step-up token, and writes the new password wrap and the header MAC. It commits with PUT /v1/vault/header under the same token, with If-Match on header_revision. A commit whose staged registration is missing gets 409 registration_missing, and the client then runs a new step-up before it repeats the registration stages. The server applies the registration and the header in one transaction, increments header_revision, consumes the token, revokes every session and returns a new session, so the client stays signed in. The Vault Key and the recovery wrap do not change.
- **Folder vault (Planned M1; ADR 0005).** The Wrap Key comes from Argon2id with the header's salt and parameters. The parameters are pinned at the first verified unlock. A later header with different parameters is a hard error that needs explicit confirmation. A new device trusts the first header it sees, the same model as an SSH host key, and the floor limits the damage. No step-up applies, because no server is involved. A folder password change keeps the salt and parameters, changes only the Wrap Key, and writes a new header_revision under the header fork rules (7.4).
- **Local unlock cache (Decided ADR 0005, M1).** The Local Unlock Key is Argon2id(password, device salt, local parameters), within the limits of ADR 0009 and never synced. The Vault Key is stored wrapped under it, in a file in the app data directory. The device salt is generated once per device, held in the keychain, and never sent. The cache is deleted on password change and rewritten on the next unlock. A device whose cached epoch is lower than the header's key_epoch deletes the cache, asks for the master password and, for a server account, signs in to fetch the new wraps. It verifies the header MAC only after it has unwrapped the new Vault Key (7.4). Lock wipes the plaintext. The password is still required at every unlock, because the Local Unlock Key derives from it (ADR 0005; ARCHITECTURE 14.2). Unlock works without network access (I35). Every derivation is checked against the floor and ceiling before memory is allocated (I5).

## 8. Security invariants

Each invariant is testable. The status shown is that of the control it tests.

- I1. The server must never receive the password, the OPAQUE export key, the Wrap Key, the Vault Key, the Recovery Key, or plaintext, in any request, log or row. RecoveryAuthKey is received, but it cannot unwrap anything. Test: record all traffic and database contents across a full registration, login, sync, password change and recovery run; search for canary values in raw, hex and base64 forms. Decided (ADR 0005, 0006, M2).
- I2. The server stores no value that can log in or unwrap the Vault Key: only the OPAQUE registration record, the header, a salted SHA-256 of RecoveryAuthKey, and the SHA-256 of each session token and each step-up token. Test: schema and database dump inspection. Decided (ADR 0005, 0006, M2).
- I3. Every encryption (records, wraps, manifests) uses XChaCha20-Poly1305 with a fresh random 24-byte nonce. Test: 100,000 encryptions under one key yield no repeated nonce; nonce length is 24. Planned (M1).
- I4. Decryption fails if vault_id, key_epoch, envelope_version, record_id or revision differs from the value in the AAD. After decryption, a payload whose record_id, revision or parents differ from the envelope, or whose item_type is unknown, is an Integrity error. Test: negative vectors for each AAD field and each repeated field, including records swapped between items and between vaults. Decided (ADR 0007, M1).
- I5. Argon2id parameters below the floor (m >= 64 MiB, t >= 3, p >= 1) or above the ceiling (m <= 1 GiB, t <= 10, p <= 16), and salts under 16 bytes, are rejected before any allocation. This covers folder headers, the local cache and the OPAQUE stretching set. Test: constants asserted against ADR 0009; mocked weak and oversized values. Decided (ADR 0009, M1).
- I6. No plaintext secret or item body reaches disk, including temp files, sync staging, logs and crash reports. Test: canary scan of data, temp and log locations after a scripted session. Planned (M1).
- I7. The Vault Key, the Wrap Key, the Local Unlock Key, the Manifest Key and the export key are zeroized on lock, idle timeout, sleep and exit. The only persisted forms are the wrapped local cache file and the device salt in the keychain. Test: disk canary scan; unit test on the lock path. Implemented (M0) for zeroize on drop of the key types; Planned (M1) for the lock path (ADR 0005, ADR 0009).
- I8. A password change re-wraps the Vault Key under the new Wrap Key, replaces the OPAQUE registration, increments header_revision, is conditional on header_revision, and leaves record ciphertext and the recovery wrap unchanged. It needs a step-up token (I46). Test: before-and-after blob comparison; a stale If-Match is rejected. Decided (ADR 0005, 0006, M2).
- I9. The recovery code is shown once, never stored or sent, and excluded from logs and the keychain. Test: log and keychain scan during vault creation. Decided (ADR 0006, M1).
- I10. No setting, environment variable or build feature may disable host key verification. Test: CI search for bypass paths; build-feature matrix. Planned (M1).
- I11. A connection to a host whose stored key differs is refused before authentication, and no channel opens. Test: `a_changed_key_is_refused_and_the_stored_key_is_never_overwritten` (betterm-core) and `changed_host_key_is_a_hard_block` (SSH fixture). Implemented (SSH slice) for the in-memory store; the vault-backed store is Decided (ARCHITECTURE 5.2, M1).
- I12. A new host key is stored only after explicit confirmation. Test: `an_unknown_host_reports_the_fingerprint_and_stores_nothing` and `a_connect_verifier_without_confirmation_stores_nothing` (betterm-core). Implemented (SSH slice) for the in-memory store; the vault-backed store is Decided (ARCHITECTURE 5.2, M1).
- I13. OSC 52 writes are dropped unless enabled for that host, and OSC 52 reads are never answered. Test: terminal adapter fed these sequences; assert clipboard and response bytes. Planned (M1).
- I14. Responses to the remote host are limited to the 7.1 allowlist. Test: the same harness; title reporting yields no output. Planned (M1).
- I15. Paste payloads never contain ESC [ 2 0 1 ~ inside bracketed-paste markers. Test: fuzzed paste payloads. Planned (M1).
- I16. No SFTP operation writes outside the chosen destination, and recursive transfers neither follow nor create symlinks by default. Test: traversal corpus (../, absolute paths, symlink entries). Planned (M1).
- I17. Remote names containing "/", "\", NUL or control characters, or equal to "." or "..", are rejected before any local path is built, and so are Windows reserved names and stream syntax. Test: same corpus. Planned (M1).
- I18. Downloads strip setuid, setgid and sticky bits. Test: mode fixture. Planned (M1).
- I19. The release CSP forbids inline script, eval and remote origins. Test: CI parses the generated policy. Planned (M1).
- I20. Remote data never reaches innerHTML or dangerouslySetInnerHTML. Test: lint rule and CI grep. Planned (M1).
- I21. Every Tauri command is allowlisted and validates its arguments in core. No shell or unscoped filesystem plugin is exposed. Test: snapshot of capability files and the command registry. Planned (M1).
- I22. Secret values cross from core to the webview only through the reveal command, which auto-hides. Test: IPC capture in an integration test. Planned (M1).
- I23. Key and secret types do not implement Serialize, Clone, Copy or Display, and their Debug output prints no bytes. Test: compile-time trait assertions and a Debug output test. Implemented (M0) for the key types in betterm-crypto and for SecretString and SecretBytes in betterm-secret (ADR 0001, ADR 0009).
- I24. A record_id seen with different bytes is rejected and nothing is overwritten. A head is a verified current-epoch record that no other verified current-epoch record lists as a parent, so an older record cannot replace a newer head. Test: put-record conflict vector; replay vector over a parent chain. Decided (ADR 0007, M1).
- I25. A manifest sequence or header_revision below the device's high-water mark is RollbackDetected and is not applied. Test: rollback vector. Decided (ADR 0007, M1).
- I26. A head that a verified manifest lists and the backend does not return is PENDING. The device retries with backoff. After 24 hours from the first pass that found it missing, it is an Integrity error for that item, and the item is not deleted locally. The server backend never produces this state. Test: truncation vector; retry test with an injected clock. Decided (ADR 0007, M1).
- I27. Concurrent edits produce a fork of heads inside one item. No second item is created. Equal bodies resolve automatically. A different body resolves through one record whose parents are all heads, so every head stays in history. Test: two-device property tests, including identical-body forks and racing resolutions. Decided (ADR 0007, M1).
- I28. A delete is a Tombstone record whose parents are all heads. A device that has seen it cannot be resurrected by a stale record, and tombstones are never removed in v0.1. Test: delete, then push a stale edit; expect a fork, not a resurrection. Decided (ADR 0007, M1).
- I29. A record above the size limit (set in M2, ADR 0007 open detail 4) is rejected with TooLarge and nothing is stored. No padding is applied. Test: oversized write. Planned (M2).
- I30. With no sync backend configured, the app opens no connections except to SSH hosts the user connects to. Test: egress check in CI. Planned (M1).
- I31. Crash reports pass the redaction filter, and a canary secret never appears in a report. Test: induced panic with canary values. Planned (M1).
- I32. Clipboard auto-clear overwrites only if the clipboard still holds Betterm's value. Test: simulated clipboard with a later user write. Planned (M1).
- I33. Release builds disable devtools and core dumps; on Linux the core process is non-dumpable. Test: release smoke test per OS. Planned (M1).
- I34. Cargo.lock must be committed, every cargo command that accepts --locked must run with it, cargo-deny must run on every change, and an MSRV job must build on Rust 1.85. Test: CI configuration check. Planned (M0). The jobs are defined in ci.yml and count as Implemented only after their first green run.
- I35. Vault unlock works without network access, from the local cache or the local header, and the master password is required each time. The cache file alone does not unlock. Test: offline unlock test; an unlock attempt with the cache and no password is refused. Decided (ADR 0005, M1).
- I36. Prelogin, login, recovery and registration responses match for known and unknown identifiers in status, headers, body shape and timing bucket, including when throttled. Test: enumeration tests in the M2 API contract suite. Decided (ADR 0008, M2).
- I37. The server rejects writes over quota, records, headers and manifests over their size limit, and requests over the rate limit. A write of at most 4 KiB may draw on the headroom pool; a manifest above 4 KiB never does (ADR 0007). Test: integration tests. Decided (ADR 0007, 0008, M2).
- I38. No betterm-server route renders a form that accepts the master password or recovery code. Test: route inventory check in CI. Planned (M2).
- I39. The server refuses to bind a non-loopback address without TLS, unless BETTERM_ALLOW_INSECURE_HTTP=1 is set, which logs a warning at start-up. Test: start-up test for each combination. Implemented (M0) for the refusal, the flag and the warning; the TLS case is Decided (ADR 0008, M2).
- I40. betterm-server does not depend on betterm-vault. Its internal dependencies are betterm-sync, betterm-crypto and betterm-secret only, so it cannot parse item payloads and holds no key that opens them. Test: scripts/check-dependency-rules.mjs. Implemented (M0); the CI job counts after its first green run (I34).
- I41. The OPAQUE setup (OPRF seed and server key pair) is not in the database and not in the Docker image. Test: image and database inspection at the M2 exit. Decided (ADR 0005, M2).
- I42. Library code does not panic on input: clippy::unwrap_used and clippy::expect_used are denied outside tests. Test: the workspace lint settings in Cargo.toml, and the CI clippy run with warnings denied. Implemented (M0) for the lint settings; the CI job counts after its first green run (I34).
- I43. Known-answer vectors pass: RFC 9106 (Argon2id), RFC 5869 (HKDF-SHA256), the XChaCha20-Poly1305 draft vectors, and Betterm vectors for each key-hierarchy step and wrap. OPAQUE vectors come in M2. Test: vectors in betterm-crypto and betterm-core. Planned (M1), as project rule 1 requires.
- I44. Password change and account deletion revoke every session and every outstanding step-up token. A session is accepted only while its idle time is under 7 days and its age is under 30 days. Test: session lifecycle tests. Decided (ADR 0005, M2).
- I45. No value derived from the password reaches the server except OPAQUE messages. The former login key type and its label are removed from every crate and document. Test: CI grep over crates and non-ADR documents for the retired type and label. Planned (M0).
- I46. Each step-up route accepts only a step-up token issued for the action that route requires (password_change, header_write, recovery_auth_change or account_delete), for the same account, requested with a session, unexpired, and not yet consumed by the commit of its action. A token for one action cannot authorize another. POST /v1/account/recovery/reset/registration and POST /v1/account/recovery/reset are the one exception (7.7). Any other request gets 403 reauth_required, the same response for every cause. Test: one negative test per cause on each route, including a token of another action and a token replayed after its commit. Decided (ADR 0005, ADR 0008, M2).
- I47. Open registration does not start without outgoing email. Closed and invite modes start without it. The verification token is accepted only in the body of POST /v1/accounts/verify. Registration responses are identical for taken and free identifiers. Test: start-up test per mode; route check that accepts the token only in the POST body; enumeration test on registration. Decided (ADR 0008, M2).
- I48. An unverified registration creates no account. A pending record expires after 24 hours, and until then prelogin, login and recovery treat it as an unknown identifier. Test: expiry test; lookup test for a pending identifier. Decided (ADR 0008, M2).
- I49. A header whose MAC does not verify under the Vault Key is not applied and is reported. The MAC key is HKDF-SHA256 over the Vault Key with info "betterm/header", and the MAC covers the fields listed in 7.4. The server stores the MAC and cannot check it. Test: flip each covered field in turn; each flipped header is refused and nothing is applied. Decided (ADR 0006, M1).
- I50. Records and manifests with a key_epoch above the header's are PENDING, not Integrity errors, and the header write with the new epoch is the only commit point of a rotation. A record or manifest with a key_epoch below the header's is superseded history, not PENDING and not an Integrity error. A head that the current manifest lists with a different key_epoch is PENDING, then an Integrity error after 24 hours (7.4). A device with the old header never applies new-epoch data. Test: crash injection after each rotation step; a racing write under the old epoch; M1 property tests (ADR 0007, open detail 19). Decided (ADR 0006, ADR 0007; M1 folder, M2 server).

## 9. Known gaps

- Offline guessing by an operator who holds the OPRF seed and a stored registration record or header (A1; ADR 0005). Offline guessing from the local cache file, once the device salt is also obtained (A5, A10).
- A fresh device cannot detect rollback to an older consistent state (A4; ADR 0007). Records written after the last manifest can be hidden, and no device detects it without an external checkpoint (ADR 0007; ARCHITECTURE question 9). Local high-water marks and record digests can be reset by whoever can write the local store (ADR 0007, open detail 15).
- Quota fill: junk records count against the quota, and the server cannot refuse them, because it cannot tell them from valid records (A12; ADR 0007). The 1 MiB headroom pool admits any write of at most 4 KiB, so junk and small rotation copies use it alike; the server applies a size test, not a type test, a fairness choice and not a security control. Without compaction, legitimate writes and rotation then fail with QuotaExceeded.
- Rotation limit: copies of old ciphertext held by a backend or backup stay readable with the old key. Rotation protects future writes and the current header, not that history (ADR 0006).
- Superseded records, manifests, headers and earlier-epoch records stay in storage and count against the quota (ADR 0007, open detail 6). Orphans from failed attempts are garbage-collected later under the quota rules; the mechanism is open with compaction (section 10, item 7). Deleted secrets persist in histories and backups.
- Visible metadata: record_id, revision, parents, key_epoch, envelope_version, ciphertext lengths, record count, the item groups that parent links imply, manifest and header sizes, timing and IP addresses. There is no padding (7.5). item_id and item_type are hidden (ADR 0007). The accounts table holds plaintext identifiers; the keyed hash protects only the rate-limit counters (ADR 0008).
- Zeroization gaps: swap, hibernation images, crash dumps and core files, allocator copies, and buffers inside russh, the IPC layer, the keychain library and opaque-ke until it is reviewed (ADR 0009; ADR 0005, open detail 9). Memory locking is not used in v0.1 (ADR 0009, open detail 4).
- The webview holds the master password and the recovery code as JavaScript strings, which cannot be wiped (Planned M1; ADR 0006; ADR 0009). Locking the vault does not close open SSH sessions in v0.1 (A5; ARCHITECTURE 5.1).
- SSH slice, password copy. Status: Residual. A host password is copied into an owned `String`, because russh's password API takes a `String`, and russh drops that copy without zeroizing it. The slice's own copies are `SecretString`. No decision exists to change this (ARCHITECTURE 4).
- SSH slice, russh private key copy. Status: Residual, not verified. russh holds the parsed private key while authentication runs, and `betterm-ssh` does not check whether `ssh-key` zeroizes it on drop.
- SSH slice, terminal input and IPC. Status: Residual until M1. Typed input is held as `SecretBytes` until it is sent, and `ShellSession::write` makes one plain copy of the caller's slice. Outside that copy, the base64 text of input, and the host passwords and key text that the webview sends with `add_host`, travel over IPC as ordinary strings that are not zeroized. Question 29 covers the master password input path; no decision covers the slice's host secrets.
- Same-user malware, cold-boot and DMA attacks are not defended (A5, A6). Coercion and rubber-hose attacks are not addressed.
- The webview engines, xterm.js, russh, russh-sftp and opaque-ke are third-party parsers and renderers. Betterm does not control their vulnerabilities.
- Sync backends rely on third-party tools for atomicity and history. A publicly readable shared folder is a user error that Betterm can only warn about.
- Availability: the operator or the network can stop sync, and the app shows only the last successful sync time. Distributed online guessing and denial of service against the server are limited, not prevented (ADR 0008). A trusted-proxy list that is too broad lets clients spoof their address.
- Email is outside Betterm's control. Verification links and notices pass through the mail provider and sit in the recipient's mailbox. A pending registration can be created by anyone for an address they do not own, until it expires after 24 hours (ADR 0008; open decision 19).
- A folder vault trusts the first header and parameters that a new device sees (ADR 0005).
- Host certificates (OpenSSH CA-signed host keys) and hardware-backed SSH keys are not supported in v0.1. Legacy algorithms are available only by per-host opt-in.
- No mobile threat model exists yet. Android backup, accessibility services, screenshot policy and iOS background behavior need an addendum before v0.3.
- No external audit, fuzzing campaign or formal verification exists. The key hierarchy, AAD design, OPAQUE use and fork rules need independent review before the v0.1 release.
- Release signing, checksums and reproducible builds are not defined, and no release job exists. Signing keys will be a single point of failure until they are hardware-backed.
- Post-quantum threats are not addressed. OPAQUE (ristretto255) and the TLS key exchange are classical. Symmetric keys are 256 bits.
- Losing the recovery code and the master password means losing the data. This is intrinsic to the zero-knowledge design (ADR 0002).

## 10. Open decisions

These are the decisions that no ADR answers. Each names what raised it. Items 1, 2, 9, 14, 16, 17 and 18 are closed and not listed. Every header write needs a step-up token (ADR 0005, ADR 0008), and the header fork procedure is in 7.4. The headroom admits any write of at most 4 KiB.

3. A user-visible fingerprint of the OPAQUE server key, for comparison at signup (A1). Pinning is decided (ADR 0005, open detail 2). The out-of-band check is not.
4. The master password strength threshold (60 bits proposed) and the passphrase recommendation (A10).
5. TLS certificate or public-key pinning for the official endpoint (A2). Decide for v0.2.
6. Omission detection after the last manifest: signed head checkpoints, or a first-sync confirmation that shows the item count and last change time (A4; ARCHITECTURE question 9).
7. Compaction: whether a backend may delete superseded records, manifests, headers and earlier-epoch records, and how devices confirm that others have seen them (ARCHITECTURE question 10; ADR 0007, open detail 6). Decide before wide server deployment.
8. Record padding and size buckets (ARCHITECTURE question 7). ADR 0007 does not pad.
10. Stale-key devices: whether a device's unsynced edits made under the old key are re-encrypted under the new one (ADR 0006, open detail 6, proposed). Decide before rotation ships.
11. The OPAQUE stretching set (Proposed, A10) must be confirmed before M2 ships, with the phone check before v0.3 (ADR 0005, open detail 3). The desktop and mobile defaults are tuned by the M1 benchmark (ADR 0009, open details 1 and 6).
12. Auto-lock default and timing, and OS authentication or biometrics before the unlock cache is used (ARCHITECTURE questions 16 and 17; DESIGN offers off, 5, 15 and 60 minutes). Closed for v0.1: locking does not close SSH sessions (A5). Whether a v0.2 setting closes them is open.
13. Whether the master password passes through the webview at all, and whether unlock input can be native (ARCHITECTURE question 29).
15. Review of opaque-ke 4 before it is added: maintenance, audit history, and zeroization of the OPRF output, the randomized password and the export key (ADR 0005, open detail 9).
19. A registration for an identifier that already has a pending record. ADR 0008 does not say whether it is answered as free or taken. Proposed: a new verified registration replaces the pending record, with the same response, so a stranger's pending record cannot hold an address for 24 hours. Decide in M2.

This document is updated when a sync backend, an IPC command, a cryptographic construction or an adversary class is added, and at each milestone (project rule 6).
