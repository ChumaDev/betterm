# Changelog

All notable changes to Betterm are listed here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/). Before 1.0.0, any release can change behavior, and the vault format can change too.

## [Unreleased]

### Fixed

- The host list shows the vault's error when the vault cannot be read, instead of an empty list. A host with two versions that differ shows the fork message, and a banner in the sidebar counts the conflicts. The fork review shows both versions and keeps the one you choose. Choosing a deletion asks for a named confirmation first.
- Quick connect no longer saves the target to the vault. Its password stays in memory until the connection opens or fails, the target is discarded, or the vault locks. A discard or a lock also cancels a connection that is still connecting, before its password is handed to the SSH layer. When one connection to a staged target opens, the other connections to that target are cancelled. This removes the 0.1.0 limitation where a lock during an attempt could leave the temporary host, with its password, in the vault.
- Two open handles to one vault file are no longer possible. Before, a second open, restore or join could rewrite the file from its own copy of the records and drop the other handle's writes. The second one is now refused with `vault-busy`, and nothing is written.
- Quick connect no longer saves a host key you trust for a target to the vault. The key is kept for that connection only (ARCHITECTURE question 27).

### Known limitations (unreleased)

- A password that a connection has already handed to the SSH layer is not recalled by a discard or a lock, and the SSH layer may still write it.
- A host key you trust for a Quick connect target is kept for that connection only, so the next connection to that target asks for the key again. A session that a connection opens after a lock is refused, and the app closes a session that opens after its tab closed.
- **Sync, identical forks.** When two devices change an item to the same content, the step that closes the fork can write a new record each time records arrive one at a time, or when both devices hold each other's records at once. The fork then stays open, and each exchange adds records. Reproduced with two and three devices. The fix changes a guarantee in ADR 0007, so it waits for a decision.

## [0.1.0] - 2026-12-03

First pre-release. The desktop app runs the local vault, SSH sessions, SFTP and folder sync on one device. There is no sync server, no keychain and no mobile app yet.

**Do not use this release for real credentials.** It has not had an external security review, two-device sync has not been tested on real devices, and the builds are not code-signed.

### Added

**Vault**
- Create a vault with a master password. A recovery code is shown once, when the vault is created.
- Unlock and lock the vault by hand. The vault also locks by itself after 15 minutes without activity. The time cannot be changed yet.
- Restore a vault from its recovery code and set a new master password.

**Hosts and groups**
- Add, edit and remove hosts, with name, address, port, user, group and tags.
- Import hosts from the local `~/.ssh/config`. `Include` and `Match` blocks are skipped. Each skipped alias is listed with its reason.
- Log in with a password or a private key, including encrypted keys and their passphrase.

**SSH sessions**
- Terminal sessions in tabs, with terminal resize.
- Quick connect to `user@host:port`. It saves a temporary host to the vault while it connects and removes it when the connection opens or fails.
- Every connection checks the server's host key. An unknown key is shown with its SHA-256 fingerprint for confirmation. A changed key blocks the connection.
- Known hosts screen: list, reset and remove stored host keys. Reset applies to the current key. A replaced key can only be removed.

**Files**
- SFTP panel for saved hosts: browse, download, upload, create folder, rename and delete. Single files up to 100 MiB.

**Folder sync (one folder per device)**
- Choose a sync folder in Settings by typing its path. The folder need not be reachable when it is saved.
- Sync now, or let Betterm sync about once a minute while the vault is open. Failed passes retry with backoff, up to one hour between tries.
- Join a vault from a sync folder on a device with no vault, using the recovery code.
- Restore a vault from a sync folder using the recovery code and a new master password.
- Concurrent edits from two devices are detected as forks. Identical edits are settled automatically.

**Interface**
- Command palette (Ctrl+K) for common actions.
- Keyboard shortcuts for tabs, the sidebar, the SFTP panel, reconnect and lock.
- English and Russian, or the system language. Chosen in Settings and stored on this device, not in the vault.

### Known limitations

- Pre-release. Do not use it for real credentials.
- **Forks.** A concurrent edit that changes one item differently on two devices leaves it forked. In this release a forked item cannot be read or changed, the host list comes back empty with no error, and there is no way to choose a version yet.
- **Quick connect.** If the vault locks while a quick-connect attempt is running, its temporary host can stay in the vault, with the password typed for it.
- No keychain. Planned for M1.
- No SSH agent logins in the app. The SSH layer supports them on Unix only. Windows agent logins are planned for M1.
- Only the Linux `.deb` is attached to this release. Windows and macOS builds are not included.
- Builds are not code-signed.
- Two-device sync has not been tested on real devices.
- The cryptography has not been reviewed outside the project. Known-answer test vectors cover the key derivations, the header MAC and the vault file header. Coverage of the other primitives is not confirmed.
- No sync server, server accounts, snippets, port forwards or mobile apps. Planned for M2 to M4.
- The interface language is stored locally, not synced.
