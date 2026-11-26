# ADR 0002: Zero-knowledge key hierarchy

Status: Partly superseded by 0005 and 0006

## Context

Betterm syncs a vault through backends the user may not trust, including the official hosted server. The requirement is that no backend can read vault contents, and that no backend receives the master password or any key that could decrypt items. The vault must also be recoverable when a device is lost and must allow a password change without re-encrypting every item.

## Decision

Steps replaced by ADR 0005 and 0006: the Master Key, the login value derived from the password, the Wrap Key derivation (server accounts take the Wrap Key from the OPAQUE export key, folder vaults derive it from Argon2id directly), and the Recovery Key code format, recovery wrap AAD and recovery authentication. The Vault Key and the two wraps stand, with the wrap AAD of ADR 0006. Item encryption stands, with the record AAD of ADR 0007.

The hierarchy is:

```
server account:  master password -> OPAQUE login or registration (ADR 0005)
                   -> export key (zeroized after the derivation)
                        -> HKDF-SHA256(export key, "betterm/wrap")       -> Wrap Key

folder vault:    master password -> Argon2id(password, header salt, header parameters)
                   -> Wrap Key

Vault Key (32 random bytes)
  -> wrapped under Wrap Key         (password slot, in the vault header)
  -> wrapped under Recovery Key     (recovery slot, in the vault header)
  -> header MAC key: HKDF-SHA256(Vault Key, "betterm/header")        (ADR 0006)
  -> manifest key: HKDF-SHA256(Vault Key, "betterm/manifest")        (ADR 0007)
  -> encrypts every record          (XChaCha20-Poly1305, ADR 0007)

Recovery Key (32 random bytes, shown once as a code)
  -> RecoveryAuthKey = HKDF-SHA256(Recovery Key, "betterm/recovery-auth")   (server accounts, ADR 0006)
```

Status of the hierarchy: Decided (ADR 0002, 0005, 0006, 0007), M1 and M2. Its code is Planned (M1) except where a section says otherwise.

Each step exists for a reason. Each reason is listed below.

### Argon2id for folder vaults, with a per-vault salt and stored parameters

Status: Planned (M1). This section covers folder vaults. Server accounts use the single OPAQUE KSF set, which is compiled into the client and never stored (ADR 0005).

- Argon2id is memory-hard, so an offline attacker who obtains a vault file pays the full memory and time cost for every password guess.
- The salt is random and per vault. Precomputed tables cannot be reused across vaults, and two vaults with the same password produce different keys.
- The parameters (memory, iterations, parallelism and the salt) are stored in the vault header. Clients read them before deriving anything. This lets the cost rise over time without breaking existing vaults.
- The floor and ceiling are constants in `betterm-crypto` (ADR 0009). Proposed, confirmed by the M1 benchmark and the M3 phone check. `validate_kdf_params` enforces them before any memory is allocated (CLAUDE.md rule 14).
- The salt is at least 16 random bytes.

### HKDF-SHA256 with distinct labels

Status: Decided (ADR 0002, 0005, 0006), M1 and M2.

- Keys for purposes other than item encryption are derived with HKDF-SHA256 and no salt. Each purpose has its own `info` label: `betterm/wrap`, `betterm/recovery-auth`, `betterm/header` and `betterm/manifest`.
- The Vault Key encrypts records directly (see Item encryption). It is an input to the labelled derivations of the header MAC key and the manifest key only.
- The derivations are one-way. The only derived value sent to a server is RecoveryAuthKey, and it does not reveal the Recovery Key (ADR 0006).

### Login value sent to the server (superseded)

Superseded by ADR 0005. The server no longer receives a value derived from the password, and it stores no salted hash of one. Server accounts log in with OPAQUE. The reasons are in ADR 0005.

### Wrap Key wraps a random Vault Key

Status: Decided (ADR 0006), M1.

- The Vault Key is random and independent of the password. Changing the password only re-wraps the Vault Key in the vault header. No item is re-encrypted.
- The Vault Key can be rotated, and recovery does not depend on the password (see below). Rotation writes new records under a new key epoch and commits the header last (ADR 0006).
- Items are encrypted directly under the Vault Key. There are no per-item keys. This is a simplification with a cost: rotating the Vault Key requires re-encrypting every item. The rotation procedure is in ADR 0006.

### Recovery Key as an independent second path

Status: Decided (ADR 0006), M1 for folder vaults and M2 for server accounts.

- The Recovery Key is random, 32 bytes, and shown to the user once as a human-readable code. Betterm does not store it and does not send it to the server in plaintext.
- The Vault Key is wrapped a second time under the Recovery Key. The user can unlock the vault on a new device with the Recovery Key and then set a new master password.
- The second wrap is ciphertext on the server. Without the Recovery Key it is useless to the server.
- If both the master password and the Recovery Key are lost, the vault cannot be decrypted. This is a property of the design, not a missing feature, and the UI states it at creation time.
- Recovery Key encoding (the alphabet, grouping, and check characters) is defined in `betterm-crypto` in M1, with test vectors. Planned (M1).

### Item encryption: XChaCha20-Poly1305 with a structured AAD

Status: Planned (M1). ADR 0007 amends the record AAD. The first-draft AAD below is superseded.

- Each record is encrypted with XChaCha20-Poly1305 under the Vault Key of its `key_epoch`, with a random 24-byte nonce.
- Superseded: the first-draft AAD `vault_id || item_id || revision || item_type`. The record AAD is now `vault_id || key_epoch || envelope_version || record_id || revision` (ADR 0007, amended). `item_id` and `item_type` moved into the encrypted payload. The AEAD tag binds the ciphertext to its vault, epoch, envelope version, record and revision. A backend cannot present a record under another `record_id` or revision without decryption failing.
- The AAD does not, by itself, stop a backend from returning an older valid revision of an item. That case is handled by known-record tracking in ADR 0003.
- A 192-bit random nonce is safe to generate randomly at the volume of a personal vault, so no nonce state is stored.
- Parents of a record are plaintext envelope fields. They are repeated inside the encrypted payload, together with `record_id`, `revision`, `item_id` and `item_type`, and each repeated field must equal the envelope field after decryption (ADR 0007). Parents are not in the AAD. See ADR 0003.

### Wrapped keys

Status: Decided (ADR 0006), M1.

- The two Vault Key wraps are XChaCha20-Poly1305 ciphertexts with random nonces. Their AAD is `vault_id || slot label || header_format_version`: `vault_id || "password" || header_format_version` for the password slot, and `vault_id || "recovery" || header_format_version` for the recovery slot (ADR 0006). The stored format version is bound, so a format change makes a wrap fail to decrypt until it is migrated.
- The header is covered by a MAC keyed from the Vault Key (ADR 0006).

### Secret handling

- Secret fields use `SecretString` and `SecretBytes`, and key types use newtypes that zeroize their bytes on drop and print as `[redacted]`. Implemented (M0) in `betterm-crypto`. The secret types move to `betterm-secret`, which depends on zeroize and secrecy only (ADR 0009, amended). Planned (M1).
- The Wrap Key and every intermediate key are dropped immediately after unwrapping the Vault Key. Planned (M1).
- The Vault Key is held in memory only while the vault is unlocked. Lock zeroizes it. Planned (M1).
- Superseded: the first draft stored the Vault Key in the OS keychain or keystore for the unlock cache. ADR 0005 replaces this. The unlock cache is a file in the app data directory that holds the Vault Key wrapped under a Local Unlock Key, which is derived from the master password. The OS keychain holds the device salt. Planned (M1).

## Consequences

What the backend learns:

- The login identifier, the OPAQUE registration record and the blinded values at each login, the header ciphertext and its MAC, and the account's storage use (ADR 0005).
- Record sizes, timestamps, record counts, `key_epoch`, `envelope_version`, `record_id` values, and the revision and parent structure (the sync protocol needs them in plaintext). Item ids and item types are not in plaintext any more (ADR 0007, amended).
- Client IP addresses and login times, from ordinary HTTP logging.

What the backend does not learn: the master password, the export key, the Wrap Key, the Vault Key, the Recovery Key, and any item content, including host names, addresses, usernames, and private keys.

Operational consequences:

- A forgotten master password is recoverable only with the Recovery Key. The hosted server cannot reset a password without it, and no email-based reset exists in v0.1. The reset authenticates with RecoveryAuthKey (Decided, ADR 0006, M2).
- Changing the password requires an unlocked device, because the Vault Key must be unwrapped before it can be re-wrapped. For a server account it also requires a step-up token (ADR 0005).
- The OPAQUE KSF set is one fixed set (ADR 0005), and folder vault Argon2id parameters are per vault (ADR 0009). Both must be checked on low-memory phones in M3. A slow unlock on a phone is the known cost.
- Using a random Vault Key makes the key hierarchy easy to test with fixed vectors: the vectors cover Argon2id, HKDF, the AEAD with AAD, and each wrap. They are M1 exit items, checked in CI on all three desktop platforms. Planned (M1).
