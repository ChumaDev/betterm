# ADR 0001: Technology stack

Status: Accepted. Amended 2026-11-26: the dependency rules (the crate `betterm-secret` and the graph that includes it), the cryptography rows of the stack table, and the vetted crate list, which names `secrecy` and `hmac` (CLAUDE.md rule 1).

## Context

Betterm is an open-source, self-hostable SSH client with desktop and mobile apps and end-to-end encrypted sync. It needs:

- One implementation of SSH, SFTP, cryptography, vault storage, and sync, shared by every platform. Duplicating this per platform would multiply the security-sensitive code.
- A terminal with xterm-level fidelity (escape sequences, Unicode, IME, selection, clipboard) on desktop and mobile.
- Desktop targets for v0.1: Linux, macOS, and Windows. Mobile targets: Android in v0.3, iOS after that.
- A small team. The UI layer must not require a separate native codebase per platform before v0.3.

## Decision

The stack is locked as follows.

| Concern | Choice |
|---|---|
| Core language | Rust stable, edition 2024 (requires Rust 1.85 or later), one Cargo workspace |
| Async runtime | tokio |
| SSH | russh |
| SFTP | russh-sftp, built on betterm-ssh |
| App shell | Tauri 2 for desktop (Linux, macOS, Windows) and mobile (Android first, iOS later) |
| UI | React, TypeScript, Vite |
| Terminal rendering | xterm.js inside the webview |
| Account login | opaque-ke 4 (OPAQUE, RFC 9807), with Argon2id as its key-stretching function (ADR 0005) |
| Key stretching | argon2 (Argon2id). Version 0.5.3, the version that opaque-ke 4.0.1 uses (ADR 0009) |
| Key derivation and AEAD | hkdf and sha2 (HKDF-SHA256, SHA-256), chacha20poly1305 (XChaCha20-Poly1305) |
| Message authentication | hmac (HMAC-SHA256) for the header MAC (ADR 0006, 0007) and for identifier hashes and throttle keys (ADR 0008) |
| Secret memory | zeroize and secrecy, behind the types `SecretString` and `SecretBytes` of the crate betterm-secret (ADR 0009) |
| Randomness | getrandom |
| Sync server | axum and sqlx on SQLite (Postgres optional later), single binary and Docker image |
| Desktop keychain | keyring crate |
| Mobile keystore | platform plugins supplied by the app shell |

Status of the cryptography rows:

- argon2, chacha20poly1305, hkdf, sha2, zeroize and getrandom are in `workspace.dependencies` and used by betterm-crypto. Implemented (M0). Their primitive functions return `NotImplemented` until M1.
- argon2 is pinned at 0.5.3, the version that opaque-ke 4.0.1 uses (ADR 0009). Implemented (M0). The Argon2id primitive that uses the pin is Planned (M1).
- secrecy and hmac are not in `[workspace.dependencies]` yet. Planned (M1). CLAUDE.md rule 1 already names both (Implemented, M0).
- opaque-ke 4 is in `workspace.dependencies`. Implemented (M0). No member uses it yet. Planned (M2).

Rules that follow from the stack:

1. All protocol, cryptography, storage, and sync logic is in Rust crates. The web frontend calls `betterm-core` through the Tauri bridge and contains no protocol or crypto code.
2. The Tauri application lives in `apps/desktop`. It is not a Cargo workspace member in the skeleton stage, because its system dependencies (webview engine, GTK or WebKit packages on Linux, platform SDKs) are heavy and would slow the core test loop. CI builds it in a separate job.
3. Only vetted crates are used for cryptographic primitives. No primitive is hand-written, and no construction goes beyond the key hierarchy in ARCHITECTURE section 6.
4. russh and russh-sftp types do not leave `betterm-ssh` and `betterm-sftp`. Replacing the SSH library later would then touch two crates.

Rejected alternatives:

- **Flutter with flutter_rust_bridge.** The UI would be Dart, with generated FFI bindings to the Rust core. Terminal rendering would need either a Dart terminal widget that we would maintain ourselves or an embedded web view. The second option removes most of the reason to choose Flutter. The FFI boundary also adds a generated binding layer for every type that crosses it.
- **Slint.** A native toolkit with its own markup language. The terminal widget and its text-input behavior would be built by us. Its licensing options (GPL, a commercial license, and a royalty-free license with conditions) would have to be checked against ADR 0004 before any use.
- **Dioxus.** Rust-native and attractive for the core-plus-UI story. Its mobile path is less mature than Tauri 2's for the Android-first schedule, and the terminal widget would still be custom.
- **egui.** Immediate-mode rendering suits tools and debug panels. It is a weaker fit for long forms, accessibility, and mobile text input. We would own the terminal renderer and the input model.
- **GPUI.** Developed for the Zed editor. It has no stability commitment for outside applications and no mobile target.
- **Electron.** Rejected for three reasons. It ships a Chromium and Node runtime per application, which is a large footprint for an SSH client. Node-side SSH code would move the security-sensitive path out of Rust. It has no mobile target. The xterm.js renderer would remain the same, so Electron adds cost without adding terminal capability.
- **Fully native UI per platform.** SwiftUI or AppKit, Jetpack Compose, WinUI, and GTK would each need a terminal view, a vault UI, and an SFTP browser. Four UI codebases are not sustainable for this team before v0.3. The shared Rust core would still apply. We may revisit a native UI for one platform if a concrete requirement the webview cannot meet appears.

## Consequences

- Each platform uses its own webview engine: WebKitGTK on Linux, WKWebView on macOS and iOS, WebView2 on Windows, and the Android System WebView on Android. xterm.js behavior (font rendering, IME, clipboard, scrollback) is verified on each engine. This is part of the M1 exit criteria.
- The IPC boundary between the webview and `betterm-core` serializes every call. Terminal output is streamed as batched events, not one call per chunk. Large payloads (file contents, SFTP transfers) never cross the bridge; they stay in Rust and only progress crosses.
- The codebase uses two languages. The TypeScript side is a view layer and should stay thin.
- Tauri mobile support is newer than its desktop support. Android is the first mobile target so that problems surface before iOS work starts. Background-socket behavior on iOS is handled by reconnect logic first (see ARCHITECTURE.md, section 12).
- `cargo test` at the workspace root does not build the Tauri shell. CI must run a separate job for `apps/desktop`.
- russh is a pure-Rust SSH implementation. Its feature coverage (for example, for agent forwarding, algorithm support, and certificate handling) and its maintenance status must be tracked as dependencies. The wrapper in `betterm-ssh` limits the blast radius of any change.
- Using Tauri 2 for both desktop and mobile means one frontend for every platform. The cost is that platform-specific behavior (keystore, background execution, file pickers) goes through plugins that the shell provides, not through shared core code.

## Dependency rules

Added 2026-11-26 as an addendum to this ADR, and amended 2026-11-26 for the crate `betterm-secret` (ADR 0009). The rules fix which workspace crates may depend on which. They are enforced by `scripts/check-dependency-rules.mjs`, which reads `cargo metadata --no-deps --locked`, and in CI by its dependency-rules job. The script also checks each crate's license against ADR 0004.

The script enforces the table below, and it passes on the current tree of eight crates (Implemented, M0). The dependency-rules job in CI is Planned until its first green run. The script and the manifests changed together, as CLAUDE.md rule 13 requires.

A crate may depend on the crates in its row and on no other workspace crate. External crates are not limited by this table.

| Crate | May depend on (workspace crates) |
|---|---|
| `betterm-secret` | none |
| `betterm-crypto` | `betterm-secret` |
| `betterm-sync` | none |
| `betterm-vault` | `betterm-crypto`, `betterm-sync`, `betterm-secret` |
| `betterm-ssh` | `betterm-secret` |
| `betterm-sftp` | `betterm-ssh`, `betterm-secret` |
| `betterm-core` | `betterm-secret`, `betterm-crypto`, `betterm-sync`, `betterm-vault`, `betterm-ssh`, `betterm-sftp` |
| `betterm-server` | `betterm-sync`, `betterm-crypto`, `betterm-secret` |
| App shells (`apps/desktop`, and any mobile shell) | `betterm-core` |

Rules:

1. A crate's workspace dependencies are exactly its row. The check fails on any other workspace dependency, and on any crate in the row that is missing. Implemented (M0).
2. `betterm-server` must not reach `betterm-vault` by any path. Its row is `betterm-sync`, `betterm-crypto` and `betterm-secret`. None of those reaches `betterm-vault` under the table, so the transitive workspace set of `betterm-server` is exactly those three. The script checks direct dependencies only. A transitive check is Planned (M1).
3. The check covers normal, build and dev dependencies. A test-only dependency on a forbidden crate is the same leak, so it fails too. Implemented (M0).
4. The table has no cycles. The exact-row check rejects every edge that the table does not list, so a cycle cannot pass. Implemented (M0) for the earlier table.
5. App shells depend on `betterm-core` only. The web frontend in `apps/ui` depends on no Rust crate. It calls `betterm-core` through the Tauri bridge, as rule 1 of the stack rules above requires. Planned: `apps/desktop` and `apps/ui` are not created yet.
6. `betterm-server` depends on no crate that handles plaintext items. Of the workspace crates, `betterm-vault` and `betterm-core` handle plaintext items. `ItemType` and the item payload model belong to `betterm-vault`, not to `betterm-sync`. The server's use of `betterm-crypto` is the OPAQUE ciphersuite type (ADR 0005), and the server never runs the key-stretching function. Decided (ADR 0001). The direct-dependency part is Implemented (M0), and the transitive part is Planned (M1), as rule 2 says. The server's use of the ciphersuite type is Planned (M2).

Open details:

- The check runs in the Linux CI job. The crate graph does not depend on the target operating system for these rules.
- The mobile shell crate does not exist yet. When it is created, its row applies unchanged.
- **betterm-sync and betterm-secret.** The table allows `betterm-secret` in every row except that of `betterm-sync`, which has no internal dependency. This ADR follows the row. `betterm-sync` holds OPAQUE messages and envelopes as opaque bytes and performs no cryptography, so it holds no secret values. If it needs one, the row changes in the same change as the table in the script.
- **Vetted crates.** CLAUDE.md rule 1 lists the crates allowed for cryptographic work, including `secrecy` and `hmac`, which ADR 0008, ADR 0009 and this ADR use (Implemented, M0). A crate joins the workspace only under CLAUDE.md rule 8. `secrecy` and `hmac` join `[workspace.dependencies]` with the code that uses them (Planned, M1).
