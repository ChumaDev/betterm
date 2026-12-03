<p align="center">
  <img src="docs/brand/logo/wordmark.svg" width="320" alt="betterm">
</p>

# Betterm

Betterm is an open-source, self-hostable SSH client. The design target is native desktop and mobile apps with end-to-end encrypted sync. In the design, hosts, identities, keys, snippets and port forwards live in a vault that the client encrypts before it is stored or synced, so the sync server holds only ciphertext. The design requires every SSH connection to verify the server's host key, and a changed key to block the connection (Implemented, SSH slice). The status table below shows what is built now.

**Status: pre-release 0.1.0 (milestone M1). Do not use it for real credentials yet.** [CHANGELOG.md](CHANGELOG.md) lists what this release contains and what it leaves out.

| Area | Status |
|---|---|
| Cargo workspace, dependency-rule check, sync server bind rules, `GET /v1/health` | Implemented (M0) |
| Secret value types (`betterm-secret`) | Implemented (M0) |
| Vault, SSH and session operations in `betterm-core` | Implemented (M1): local vault, password and key logins, host-key verification, known-host list, reset and removal. Unix agent logins exist in the SSH layer, with no app path yet. Planned (M1): Windows agent logins |
| Cryptographic primitives | Implemented (M1). Known-answer vectors for the key derivations, the header MAC and the vault file header: Implemented (M1) |
| Local vault: create, unlock, lock, recovery code | Implemented (M1) |
| SSH sessions, host-key verification and known hosts | Implemented (M1). Planned (M1): Windows agent logins |
| Folder sync: sync folder, automatic and manual passes, join and restore from a folder | Implemented (M1). Two real devices: not tested |
| Server sync, OPAQUE login, server storage of ciphertext only | Planned (M2) |
| Snippets and port forwards | Planned (M2) |
| Android app | Planned (M3) |
| iOS app and Mosh | Planned (M4) |

The sync server, `betterm-server`, implements only the bind rules and the health route (Implemented, M0). Its account and sync routes are Planned (M2).

## Routes

| Method | Path | Response | Status |
|---|---|---|---|
| GET | `/v1/health` | `{"status":"ok"}`. No version or other field. | Implemented (M0) |

The account, sync and recovery routes are Planned (M2). They are described in `docs/ARCHITECTURE.md`, section 8, and are not listed here until they are built.

## Documentation

- `docs/ARCHITECTURE.md`: crates, data flow, key hierarchy, data model, and sync model
- `docs/THREAT_MODEL.md`: assets, adversaries, mitigations, and status of each control
- `docs/DESIGN.md`: product scope and milestones
- `docs/adr/`: architecture decision records
- `SECURITY.md`: how to report a vulnerability

## Requirements

Rust 1.89 or later. The Tauri desktop app in `apps/desktop/src-tauri` is a workspace member. On Linux it needs the GTK and WebKit development packages listed in `.github/workflows/ci.yml`.

## Build and test

Every cargo command that accepts `--locked` must pass it, so the build uses `Cargo.lock` unchanged. `cargo fmt` does not accept `--locked`, because it does not resolve dependencies.

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
node scripts/check-dependency-rules.mjs
cargo deny check
```

`cargo deny` needs `cargo install cargo-deny --locked`. The dependency-rule script (Implemented, M0) reads `cargo metadata --no-deps --locked` and fails when a crate depends on a crate that ADR 0001 does not allow.

## Run the sync server

The bind rules in this section are Implemented (M0). The server listens on `127.0.0.1:8080` unless `BETTERM_LISTEN` is set. The value must be an IP address and a port.

A non-loopback address is refused unless TLS is configured or `BETTERM_ALLOW_INSECURE_HTTP=1` is set. TLS is Planned (M2), so until it lands the flag is the only way to bind a non-loopback address. The server logs a warning when the flag is used.

```sh
cargo run -p betterm-server --locked
curl http://127.0.0.1:8080/v1/health
```

## Licenses

Licensing is Accepted (ADR 0004).

- `crates/betterm-server`: GNU Affero General Public License, version 3 or later (`AGPL-3.0-or-later`). Text in `LICENSE-AGPL`. The text is copied from the SPDX license-list-data repository (`https://raw.githubusercontent.com/spdx/license-list-data/main/text/AGPL-3.0-or-later.txt`), because `gnu.org` was unreachable from the build environment. It must be checked against `https://www.gnu.org/licenses/agpl-3.0.txt` before the first release.
- All other crates and future apps: Mozilla Public License, version 2.0 (`MPL-2.0`). Text in `LICENSE-MPL`.

Contributions require a Developer Certificate of Origin 1.1 sign-off (`git commit -s`). Betterm does not use a contributor license agreement. See `docs/adr/0004-license.md`.
