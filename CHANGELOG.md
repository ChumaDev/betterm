# Changelog

All notable changes to Betterm are listed here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/). Before 1.0.0, any release can change behavior, and the vault format can change too.

## [0.1.0] - 2026-12-03

First pre-release. The desktop app runs the local vault, SSH sessions, SFTP and folder sync on one device. There is no sync server, no keychain and no mobile app yet.

**Do not use this release for real credentials.** It has not had an external security review, two-device sync has not been tested on real devices, and the builds are not code-signed.

### Added

**Vault**
- Create a vault with a master password. A recovery code is shown once, when the vault is created.
- Unlock and lock the vault. The vault also locks by itself after a period without activity.
- Restore a vault from its recovery code and set a new master password.

**Hosts and groups**
- Add, edit and remove hosts, with name, address, port, user, group and tags.
- Import hosts from an OpenSSH config file.
- Log in with a password, a private key (including encrypted keys) or an SSH agent. Agent logins work on Unix only.

**SSH sessions**
- Terminal sessions in tabs, with terminal resize.
- Quick connect to `user@host:port`. Quick connect does not save the host.
- Every connection checks the server's host key. An unknown key is shown with its SHA-256 fingerprint for confirmation. A changed key blocks the connection.
- Known hosts screen: list, reset and remove stored host keys.

**Files**
- SFTP panel: browse, download, upload, create folder, rename and delete. Single files up to 100 MiB.

**Folder sync (one folder per device)**
- Choose a sync folder in Settings. Run a sync now, or let Betterm sync about once a minute while the vault is open.
- Join a vault from a sync folder on a device with no vault, using the recovery code.
- Restore a vault from a sync folder using the recovery code and a new master password.
- Concurrent edits from two devices are detected as forks. Identical edits are settled automatically.

**Interface**
- Command palette for common actions.
- English and Russian. The language is chosen in Settings and stored on this device, not in the vault.

### Known limitations

- Pre-release. Do not use it for real credentials.
- No keychain. Planned for M1.
- No agent logins on Windows. Planned for M1.
- Only the Linux `.deb` is attached to this release. Windows and macOS builds are not included.
- Builds are not code-signed.
- Two-device sync has not been tested on real devices.
- The cryptography has not been reviewed by anyone outside the project. Betterm's own known-answer test vectors are not in place yet. Planned for M1.
- No sync server, server accounts, snippets, port forwards or mobile apps. Planned for M2 to M4.
- The interface language is stored locally, not synced.
