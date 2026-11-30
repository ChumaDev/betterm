# Betterm design

Status: draft 0.3. This document is the design target. No screen in it is implemented yet, and its present-tense statements in sections 5 to 9 describe the target, not the current code. Status labels follow `CLAUDE.md` rule 15: Implemented (M0), Decided (ADR and milestone) or Planned (milestone). A control that carries no label is Planned for the milestone of its screen. Each screen names the release that ships it: v0.1 (M1), v0.2 (M2), M3 (phone) or M4. Scope: the v0.1 desktop screens. v0.2 items are marked wherever they appear, and the phone layout is a forward reference for M3.

Files in this design set:
- `docs/design/tokens.json`: color (both themes), type, spacing, radii, elevation, motion, terminal palette.
- `docs/design/mockup.html`: static mockup at 1440 x 900 and 390 px. It shows the target state, so v0.2 items carry a "v0.2" tag. No external requests. It draws only the screens listed under Mockup coverage below. Open it in a browser. Add `data-theme="light"` to `<html>` to preview the light theme.
- `docs/design/check-contrast.mjs`: checks every text and non-text pair in both themes. Run `node docs/design/check-contrast.mjs`.

The UI must hold no key material and persist no decrypted data (`docs/ARCHITECTURE.md`, section 2).

## Mockup coverage

Each screen or state named in sections 3 to 8 is either drawn in `docs/design/mockup.html` or labelled here as not drawn. The mockup changes no layout for this pass.

| Section | Screen or state | In `mockup.html` |
|---|---|---|
| 3 | Window: sidebar, tab bar, terminal, SFTP panel, status bar | Drawn at 1440 x 900 |
| 4 | Narrow desktop: icon rail (under 1100 px) and SFTP overlay sheet (under 900 px) | Not drawn |
| 5.1 | No vault, no hosts, empty lists | Not drawn |
| 5.2 | Create vault, steps 1 to 3 | Not drawn |
| 5.3 | Locked vault, unlock errors, lock with open sessions and transfers | Not drawn |
| 5.4 | Restore with recovery code | Not drawn |
| 5.5 | Host editor | Not drawn |
| 5.6 | Identity and key import | Not drawn |
| 5.7 | Host-key prompt | Not drawn |
| 5.8 | Changed host key and reset flow | Not drawn; the sidebar flag "Host key changed" is drawn |
| 5.9 | Session tab states | Drawn: Connected, Activity, Disconnected (tab only). Not drawn: Connecting, Reconnecting, Auth failed, Unreachable, Blocked |
| 5.10 | SFTP panel | Drawn: listing, filter, selected file, transfer in progress. Not drawn: loading, empty, permission denied, disconnected, transfer failed, name clash, delete |
| 5.11 | Command palette | Drawn open, with a query and results. Not drawn: empty query, no match |
| 5.12 | Snippet runner (v0.2) | Not drawn; the sidebar entry, toolbar icon and palette group are drawn |
| 5.13 | Known hosts | Not drawn; the sidebar entry is drawn |
| 5.14 | Sync folder, conflict review, sync banner | Not drawn |
| 5.15 | Settings | Not drawn |
| 5.16 | Toasts and banners | Not drawn |
| 8 | Phone session screen, keyboard closed | Drawn: header, terminal, accessory row, tab bar |
| 8 | Phone keyboard open, full-screen SFTP, transfer sheet, and the Hosts, Keys and Settings screens | Not drawn; the tab bar items are drawn |

## 1. Principles

1. **Terminal first.** The terminal is the largest surface and stays visible. Chrome is compact. The SFTP panel and the palette dock beside or overlay the terminal and never replace it.
2. **Keyboard first.** Every action has a shortcut or a palette entry. Focus is always visible. The mouse is an alternative path, not the only one.
3. **No silent data loss.** Conflicts, host-key changes, failed transfers, overwrites and discarded edits are shown and need an explicit choice. Nothing is replaced or dropped without a visible record.
4. **Calm density.** Dark surfaces, one accent, 13 px UI labels, 40 px rows. Status is a dot plus a text label. No illustrations, gradients or glass effects.

## 2. Scope and milestones

| Area | Release | Where |
|---|---|---|
| Vault create, unlock, lock | v0.1 (M1) | 5.2, 5.3 |
| Recovery code: show once, regenerate | v0.1 (M1) | 5.2, 5.15 |
| Restore with recovery code, folder vault (clean profile; M1 exit test) | v0.1 (M1) | 5.1, 5.3, 5.4 |
| Restore with recovery code, server account (clean profile; M2 exit test) | v0.2 (M2) | 5.1, 5.3, 5.4 |
| Hosts, groups, tags, host editor | v0.1 (M1) | 5.5 |
| Identities and keys, passphrase import | v0.1 (M1) | 5.6 |
| Host-key prompt, changed-key block, known hosts | v0.1 (M1) | 5.7, 5.8, 5.13 |
| Session tabs, states, basic SFTP | v0.1 (M1) | 5.9, 5.10 |
| Folder sync and conflict review | v0.1 (M1) | 5.14 |
| Command palette | Shell in v0.1 (M1), polish in M4 | 5.11 |
| Quick connect | v0.2 (M2) | 5.1, 6; open question 9 |
| Snippet runner | v0.2 (M2) | 5.12 |
| Port forwarding | v0.2 (M2) | Sidebar entry only; open question 10 |
| Server sync, OPAQUE account login, server Docker image | v0.2 (M2) | Open question 11 |
| Phone layout | M3 (Android, v0.3) | 8 |
| Dual-pane SFTP, iOS, Mosh | M4 | Not designed here |

**v0.1 scope (M1).** A desktop app with a local vault; hosts and groups; identities and keys; SSH terminal with tabs; known hosts; basic SFTP; folder sync; the recovery code, shown once, replaceable by rotation, and usable to restore a folder vault. The sidebar has four entries: Hosts, Keychain, Known hosts and Settings.

**v0.2 items (M2).** Snippets, port forwarding, quick connect, server sync with OPAQUE login and the `betterm-server` Docker image, and restore of a server account with the recovery code on a clean profile. None of these is in the v0.1 build. The mockup marks them with a "v0.2" tag wherever they appear as text: the sidebar, the tab bar and the palette. Icon-only controls, such as the snippet button in the terminal toolbar, carry the marker in their tooltip.

**Not in v0.1.** The v0.2 items above, Android (M3), iOS, Mosh, dual-pane SFTP (M4), team vaults, SSO, autocomplete and plugins. Team vaults are designed later and are not built.

## 3. Information architecture

```
Window
├─ Sidebar (260 px): brand, search, Hosts (groups and rows), Keychain,
│                    Known hosts, vault state, Settings
└─ Main: session tabs, then per tab a terminal with toolbar,
         SFTP panel (320 px, collapsible), status bar
Overlays: command palette (Ctrl K), slide-over editors (480 px), modal dialogs
```

- The v0.1 sidebar has Hosts, Keychain, Known hosts and Settings. Snippets and Port forwarding are v0.2 (M2). The mockup shows them between Keychain and Known hosts with a "v0.2" tag, because the mockup shows the target state.
- The sidebar search covers hosts and keys in v0.1. Snippets join it in v0.2. The mockup's placeholder names snippets, which is the v0.2 target.
- A tab belongs to one host. Opening the same host again creates a second tab.
- Closing a connected tab ends its connection. Ctrl Shift W closes at once and a toast offers Reopen for 10 seconds. Sidebar state persists across launches; session tabs are not restored after a restart in v0.1.

## 4. Layout and sizing

Desktop, 1440 x 900 reference:
- Sidebar 260 px. Tab bar 40 px. Terminal toolbar 36 px. Status bar 28 px. SFTP panel 320 px. Host rows 40 px, nav rows 36 px, group and file rows 32 px. Icon buttons 28 px. Icons display at 20 px on a 24 grid with a 1.5 stroke.
- Window under 1100 px: sidebar becomes a 56 px icon rail with labels as tooltips, and the SFTP panel is 288 px. Under 900 px the SFTP panel opens as an overlay sheet on the terminal. The mockup draws only the 1440 x 900 reference and the phone layout, so these narrower states are not drawn.

Phone, below 600 px: single column (section 8). Tablet widths are not designed in v0.1.

Spacing is on a 4 px grid, with panel padding of 12 or 16 px. Radii: 6 px for controls, 8 px for cards, 12 px for dialogs and the palette.

Type: UI in Geist. Labels 13/18 medium, body 14/20, headings 16/24 semibold, window titles 20/28. Addresses, paths, fingerprints and sizes in Geist Mono at 12/16. Terminal at 13/18 on desktop and 12/17 on phone. The smallest text is 11 px, used only for micro labels.

Typefaces are Geist for interface text and Geist Mono for the terminal, code, addresses, paths and fingerprints. Both come from The Geist Project Authors and are licensed under the SIL Open Font License, Version 1.1 (OFL 1.1). The license texts are `docs/design/fonts/LICENSE-Geist.txt` and `docs/design/fonts/LICENSE-Geist-Mono.txt`.

Geist and Geist Mono are chosen for legibility of interface and terminal text, as one matched pair from one design. OFL 1.1 allows the fonts to be bundled and redistributed with open-source software, which fits an open-source, self-hostable app. The app bundles the fonts at build time and the mockup loads them from `docs/design/fonts/`, so no font request leaves the device.

Files: `docs/design/fonts/` holds WOFF2 files for Geist 400, 500 and 600 and Geist Mono 400 and 500, in the Latin, Latin Extended and Cyrillic subsets. They come from `@fontsource/geist` and `@fontsource/geist-mono`, version 5.3.0. Only these weights are bundled, so a Geist Mono 600 request renders at 500.

Fallbacks: interface text falls back to system-ui, and terminal text falls back to ui-monospace. The type scale and line heights are unchanged. Line heights are set in pixels, so the new faces need no change to them.

## 5. Screens and states

Rules for every screen: say what is happening in plain words. Errors state what happened, what Betterm did, and the next action, without blame. Buttons use verbs ("Create vault", "Trust and connect"), never "OK" or "Submit". Every field has a visible label.

### 5.1 First run and empty states
- **No vault.** A centered panel with primary "Create vault". It also offers "Restore with recovery code" (ghost): for a folder vault in v0.1 (M1), for a server account in v0.2 (M2). Text: "Betterm keeps your hosts and keys in an encrypted vault on this device."
- **No hosts.** Sidebar section reads "No hosts yet." with "New host" (primary). In v0.2 "Quick connect" (ghost) joins it. A search with no matches reads "No hosts match "db"." with "Clear search".
- **Other empty lists** (keychain, known hosts, and snippets in v0.2) show one sentence about what the list holds and one action. Known hosts: "Betterm saves a host key here the first time you trust it." The screen shows this sentence with the heading "No known hosts yet", and its action is the sidebar's "Known hosts" entry, not a button.

### 5.2 Create vault (three steps, "Step 1 of 3")
1. **Master password.** Fields "Master password" and "Confirm master password", each with show/hide. A strength meter (ProgressBar with the words "Fair" or "Strong") and one concrete hint, such as "Use four or more unrelated words." Validation on blur. Helper line: "Betterm cannot recover this password. Your recovery code can." An Advanced disclosure shows the Argon2id memory, iteration and parallelism settings, read-only. Primary "Continue".
2. **Recovery code.** The code has 56 Base32 characters in 14 groups of four, separated by hyphens, in mono. It is 32 random bytes followed by a 3-byte checksum (ADR 0006). The UI calls it a recovery code. It is shown once: Betterm stores it in no form and cannot show it again (Decided, ADR 0006; M1). Actions: "Copy" and "Print". There is no save-to-file action. A lost code is replaced only by regenerating it (5.15). Confirmation: "Type the two groups named on screen to confirm you saved it." The two groups are picked at random for each vault. Continue stays disabled until both match. Back is allowed and keeps the same code. There is no skip.
3. **Done.** "Vault created. Your hosts start empty." Primary "Add a host".

### 5.3 Locked vault
The locked screen replaces the sidebar and main area. It shows the vault name, "Locked at 10:42", a field "Master password", primary "Unlock" and a ghost link "Restore with recovery code" (folder vault in v0.1, M1; server account in v0.2, M2).
- Unlocking: the button reads "Unlocking" with an inline spinner. Operations under 1 s show no skeleton.
- Wrong password: "Could not unlock with this password." The field keeps its text and focus returns to it.
- Rate limit (server accounts, v0.2): "Too many attempts. Try again in 30 seconds." with a live countdown. The button stays disabled until it reaches zero. The delay grows with each failed attempt and is capped at 15 minutes (ADR 0008).
- Unlock cache: not in v0.1 (ADR 0011, ruling 4B). The master password is needed at every launch. ADR 0005's cache was planned for M1 desktop. The cache removes only the server round trip and never the password, so the screen shows the password field on every unlock. The unlock screen has no keychain-only step. When another device rotates the vault (5.15) and this device sees a header with a higher key epoch than its own, a device with an unlock cache, in a later version, deletes it and asks for the master password (ADR 0011, ruling 4B). For a server account, it also signs in to fetch the new wraps. A folder vault reads the new header file instead (ADR 0005). Betterm unwraps the Vault Key with the password, then verifies the header MAC under the new key. Until that succeeds, the header is not applied and sync stays pending (ADR 0006).

Locking (Ctrl Shift L or the auto-lock timer) zeroizes the Vault Key, the in-memory index and every cached key (Planned, M1). Decided for v0.1 (ADR 0011, ruling 3A): locking closes the open SSH and SFTP sessions. The tabs leave the screen when the vault locks, so a session that stays open cannot be shown or closed by the user, and this replaces the earlier rule that the sessions stay connected (`ARCHITECTURE.md` section 5.1). The lock screen therefore shows no session count in v0.1. A setting that keeps them open may come in v0.2 (question 3). A reconnect needs an unlocked vault, because reopening reads the host configuration (`ARCHITECTURE.md` section 5.3). The core closes the sessions on every lock, manual and automatic (Implemented, M1, local vault). Active SFTP transfers block the lock (Planned, M1). The dialog names them and offers "Cancel transfers and lock" or "Wait for transfers".

### 5.4 Restore with recovery code (folder vault v0.1, M1; server account v0.2, M2)
A separate screen, reached from the locked vault or the no-vault panel. The field "Recovery code" accepts the code with or without hyphens and spaces, in any letter case. A code that fails the local checksum is rejected before any request is sent: "This recovery code has a typing error. Check each group." A server account first asks for the server address and the account identifier. A folder vault asks for its folder. Mismatch: "That recovery code does not match this vault." The same text appears for an unknown account identifier (ADR 0008). On success Betterm asks for a new master password before the vault is used again. The recovery code and the Vault Key do not change, so no new code is shown. A server account then signs in with the new password, because the reset issues no session (ADR 0006). Folder restore: Planned, M1 (`ARCHITECTURE.md` section 13, M1 exit criterion 5). Server restore: Planned, M2 (M2 exit criterion 5).

### 5.5 Host editor (slide-over, 480 px)
Opens from New host, Edit, or the host row menu. Fields in order: Label; Address (host name or IP); Port (default 22); Username; Authentication (password, key from Keychain, or a saved identity); Group (combobox that can create groups); Tags (chips, Enter adds); Notes (optional).
- Validation on blur. Address: "Enter a host name or an IP address." Port: "Use a number from 1 to 65535."
- Footer: "Test connection" (ghost) on the left; "Cancel" (ghost) and "Save host" (primary) on the right. A test connects without opening a tab and shows the same host-key prompt as a real connection.
- Closing with changes (Esc, Cancel) asks "Discard changes to api-01?" with "Keep editing" (default focus) and "Discard changes" (danger outline).
- States: new, editing, saving ("Saving" on the button), saved (toast), testing, test passed, test failed with the reason, field error.

### 5.6 Identity and key import
Keychain > "Add key" opens a dialog. Identities (name, username, password or key) use the same dialog in form layout.
1. Source: "Choose file" (native dialog) or paste the key text. Pasted text is cleared from the field once parsed.
2. Parsed: key type, SHA256 fingerprint (mono), comment, and an editable Name that defaults to the comment.
3. Passphrase needed: field "Key passphrase" with the note "Betterm stores the passphrase encrypted in the vault." Checkbox "Remember passphrase in vault", on by default. When off, Betterm asks on every connect.
4. Wrong passphrase: "That passphrase does not open this key." The field clears and focus returns to it.
5. Unsupported format: "This key format is not supported. Convert it with ssh-keygen and try again."
6. Done: "Key added. The original file is unchanged." Betterm never deletes or edits the source file.

### 5.7 Host-key verification (unknown host)
Modal, blocking, focus trapped, default focus on Cancel.
- Title: "Verify the host key for api-01."
- Body: "Betterm has not connected to this server before. Compare the fingerprint below with the one from your server administrator or the server console."
- Rows: Host (address and port, mono), Algorithm (for example ssh-ed25519), Fingerprint (SHA256, mono, selectable, Copy).
- Actions: "Cancel" (ghost, default) and "Trust and connect" (primary). The trusted key is saved to Known hosts with the date. There is no "always accept" option and no checkbox that skips verification.

### 5.8 Changed host key (hard block)
Modal with a danger banner (danger.subtle background, danger icon and text). The block has no connect action.
- Title: "Host key changed for router."
- Body: "The server presented a different key than the one saved on 3 Oct 2026. A reinstall can cause this. It can also mean the connection is being intercepted. Betterm stopped the connection and sent no credentials."
- Two columns, "Saved" and "Presented", each with its fingerprint in mono.
- Actions: "Close" (primary, default focus) and "Review known host" (ghost), which opens 5.13. The tab reads "Blocked: host key changed" and shows no output.
- Reset is a separate flow started from Known hosts, not from this dialog:
  1. Explanation with the same facts, and "Reset saved key" (danger outline).
  2. The user types the host name ("router") to confirm.
  3. The unknown-host prompt (5.7) shows the new fingerprint. Action: "Trust new key and connect."
  4. Known hosts keeps the old fingerprint with "Replaced 26 Nov 2026", so the change stays on record.

### 5.9 Session tabs and states

| State | Tab | Terminal | Status bar | Actions |
|---|---|---|---|---|
| Connecting | outline warn dot, "Connecting" | "Connecting to api-01 (10.0.4.11:22)", then "Authenticating with identity ops" | Connecting | Cancel |
| Connected | no glyph | live output | Connected, latency | none |
| Activity | info dot after the name (unfocused tab only) | live output | unchanged | dot clears on focus |
| Reconnecting | warn dot | "Connection lost. Reconnecting, attempt 2 of 5 in 2 s." | Reconnecting | Stop |
| Disconnected | muted x-circle, "Disconnected" | scrollback kept; "Connection closed by remote host."; input disabled with a banner | Disconnected | Reconnect (Ctrl Shift R), Close tab |
| Auth failed | danger icon | "Authentication failed for deploy with the selected identity." | Failed | Change identity, Retry |
| Unreachable | danger icon | "Could not reach 10.0.8.20:22 after 10 seconds." | Unreachable | Retry, Edit host |
| Blocked | danger icon | none | Blocked | Review known host |

Reconnect backs off 1, 2, 4, 8 and 16 seconds, then stops at five attempts and moves to Disconnected. Reconnecting never resends a command. Each state has an icon or text as well as color, and state changes go to a polite live region.

### 5.10 SFTP panel
Layout: header (title, host, upload, new folder, refresh), breadcrumb (middle segments collapse to an ellipsis), filter field, file table (name, size, modified), transfer list at the bottom. The collapse toggle sits in the terminal toolbar, so it stays visible when the panel is hidden.
- Loading: inline text under the header for under 1 s, skeleton rows beyond that.
- Listing: folders first, sortable by name, size or modified.
- Empty folder: "This folder is empty." with "Upload files".
- Permission denied: "You cannot open /root with this identity. Choose another folder." The breadcrumb stays on the last readable folder.
- Disconnected: "Connection lost. Files are unavailable until reconnected." with "Reconnect".
- Transfer in progress: name, direction, destination, progress bar (accent), bytes, speed, time left, Cancel.
- Transfer failed: "Upload of Cargo.lock stopped at 41%. The remote folder is not writable." Actions "Retry" and "Choose folder". Partial data lives under a `.betterm-part` name and is removed on cancel.
- Name clash: "A file named tokens.json already exists here." with "Replace" (danger outline), "Keep both" and "Skip" (default focus). No silent overwrite.
- Delete: the confirmation names the item and says whether a folder has contents. "Delete" is danger outline, default focus on Cancel.
- Shortcuts in the panel: F2 rename, Delete delete (with confirmation), Ctrl A select all.

### 5.11 Command palette (Ctrl K)
Centered, 640 px wide, 96 px from the top, over a scrim. The input placeholder reads "Search hosts, keys and actions" in v0.1 and "Search hosts, snippets and actions" from v0.2. A context line names the target session.
- Empty query: "Recent" (last five hosts and commands), then "Actions".
- Results grouped Hosts, Keys and Actions in v0.1. Snippets (v0.2) join the groups. Each group shows five results and "Show more".
- Arrow keys move the selection. Enter runs. Shift Enter runs a host or snippet in a new tab. Esc closes and returns focus. Matched text is accent-colored.
- Prefixes narrow the scope: `>` actions, `@` hosts, `#` snippets (v0.2).
- No match: "No matches for "xyz"." Suggested rows: "New host named xyz" and, in v0.2, "New snippet".
- Not offered on the phone layout. Search lives in the Hosts tab.

### 5.12 Snippet runner (v0.2, M2)
Not built in v0.1. The design is fixed here so the v0.1 layout leaves room for it. Opens from the Snippets nav item, the terminal toolbar, the palette, or Ctrl Shift S. A 480 px slide-over.
- List: name, first line of the command in mono, tags. Search at the top.
- Detail: the full command in a mono block. Variables appear as labelled fields with defaults. Target: the current session (default).
- Run mode per snippet: "Run now" (sends Enter) or "Insert only". Snippets marked "Confirm before run" show a dialog naming the command and the host. The text appears in the terminal before it is sent, so scrollback shows what ran.
- Missing variable: "Enter a value for {{branch}}." The field is marked invalid on blur.
- Empty: "No snippets yet. Snippets are saved commands you run in a session." with "New snippet".

### 5.13 Known hosts
A table: Host, Algorithm, Fingerprint (SHA256, mono, middle-truncated, copy), First verified, Last used. Row menu: "Reset saved key" (danger, opens the reset flow in 5.8) and "Remove" (danger; the confirmation says the next connection asks again). The detail view lists every replaced key with its date.

Status: Implemented (M1, local vault) for the table, the reset and the remove. The app draws the table with a Status column ("Current" or "Replaced <date>"), so a replaced key is a row, not a detail view. Only a current key offers a reset. The row actions are buttons, not a menu. The reset asks the user to type the host name, as 5.8 step 2 does. Planned (M1): the per-host detail view of replaced keys.

### 5.14 Sync folder and conflict review (v0.1, folder backend; Decided, ADR 0007; M1)
- Settings > Sync: folder path chosen with the native dialog, "Last synced 2 min ago", "Sync now" (ghost). Folder sync supports Syncthing, iCloud Drive, Dropbox or git folders (`ARCHITECTURE.md` section 5.4). The folder holds only encrypted records, headers and manifests.
- Banner at the top of the sidebar, warning.subtle: "2 conflicts need review" with "Review". It stays until every conflict is resolved.
- A head is a verified current-epoch record that no other verified current-epoch record lists as a parent. The current epoch is the key epoch in the header (ADR 0006). A conflict is an item with more than one head, which happens when two devices edit the same version. Conflict review shows each version side by side, with changed fields highlighted. Each version has "Use this version". "Edit and combine" opens a field editor, pre-filled from the versions, for a merged value. Either choice writes one resolution record. Nothing is copied: the item count does not change, and every replaced version stays in the item's history.
- Versions with identical content resolve automatically and never prompt. They appear only in history.
- A host deleted on one device and edited on another shows "Deleted on another device" with "Keep edited" and "Delete". "Delete" is danger outline and needs a named confirmation. Both are explicit choices, and neither wins silently. v0.1 has no Restore action for this case (Planned, M1; `ARCHITECTURE.md` section 5.4).
- Records that fail verification (failed decryption, mismatched fields, or a record ID with different bytes) are not shown as conflicts. Betterm keeps them, excludes them from the item, lists them in the sync log with a count, and continues syncing.
- Rollback: if the folder holds a vault state older than the newest state this device has verified, sync stops and shows "The sync folder has an older vault state than this device has seen. Nothing was changed." Actions: "Keep newer state" (primary, default focus) and "Accept older state" (danger outline, after a named confirmation). Nothing from the older state is applied until the user accepts it.

### 5.15 Settings
A left list: Vault, Sync, Terminal, Keyboard, Language, About.
- **Vault:** auto-lock (off, 5, 15, 60 minutes); unlock cache toggle naming the OS keychain (not in v0.1, ADR 0011), which removes only the server round trip and never the password; "Change master password", which replaces only the password wrap, so the Vault Key, the records and the recovery code stay the same. For a folder vault, the KDF salt and Argon2id parameters are kept. For a server account the step-up login runs first, because its export key opens the current password wrap; the registration stages follow, and the header commit comes last. The header is written as a new revision (Decided, ADR 0005 and ADR 0006; M1 folder, M2 server); "Regenerate recovery code" (below); "Lock vault now".
- **Regenerate recovery code.** The row shows the text "Creates a new recovery code and re-encrypts the vault. Old codes stop working. Copies of old ciphertext held by a backend or backup stay readable with the old key." (Decided, ADR 0006; M1.) The button is disabled while any conflict is open, with the text "Resolve the open conflicts first." It is also refused when the quota has no room for a second copy of the live records. Betterm then does not start and says so, before the first write (ADR 0006). The rotation then runs in this order (ADR 0006, Rotation):
  1. Betterm creates a new Vault Key and a new recovery code. Nothing is written yet.
  2. The new code appears once, in the form of 5.2 step 2: Copy, Print, and the two-group confirmation. Continue stays disabled until the confirmation matches. Cancel at this point changes nothing, because nothing has been uploaded.
  3. Every live item is re-encrypted under the new Vault Key and uploaded. A ProgressBar shows the count ("Re-encrypting records, 412 of 1,980") and the text "Keep Betterm open until this finishes." Other devices do not use these records yet, because the header still names the current key.
  4. Betterm first checks that no item's head has changed since step 3. If one has, it goes to step 5. Otherwise, immediately before the commit, the user enters the master password once. A server account runs an OPAQUE login on the step-up route for the `recovery_auth_change` action, which issues a token that is valid for 5 minutes and that the commit consumes. That step-up runs immediately before the commit, because its export key re-wraps the password slot. A folder vault derives the new wraps from the password. The commit writes the new header, with the new password wrap, the new recovery wrap and one more header revision. This is the only point at which the header changes.
  5. If the commit is stale or fails, Betterm re-reads the current state, re-encrypts every record under the new Vault Key, uploads them and retries the commit from step 3. It does not reuse the records of the earlier attempt. The code from step 2 stays valid while the header still names the same key. If the vault has moved to another key, Betterm starts again at step 1, with a new code and a new confirmation.

  The old code stops working at the commit. A rotation that fails after step 3 leaves unused records behind. They count against the quota until they are garbage-collected under the quota rules (ADR 0006, rotation step 5). Other devices with an unlock cache, in a later version, delete it when they see a header with a higher key epoch (5.3; ADR 0011, ruling 4B).
- Linux without a Secret Service (a later version with an unlock cache, ADR 0011): the unlock cache row reads "Unavailable on this system. The password is needed at each launch."
- Terminal: monospace family, size 10 to 20, cursor shape, scrollback lines, "Terminal keeps Ctrl K" (question 2).
- Keyboard: the shortcut table from section 6, read-only in v0.1.
- Language: system locale by default, or an override to English or Русский (each language's own name). The choice is stored on this device (ADR 0010).

### 5.16 Feedback patterns
- Success toasts dismiss after 6 seconds at bottom right; errors stay until dismissed. Reversible actions (delete host, close tab, remove known host) offer Undo for 10 seconds.
- Persistent state (conflicts, sync failure, disconnected session) uses an inline banner. Dialogs are reserved for decisions that cannot be undone or that change trust.

## 6. Keyboard shortcuts

Linux and Windows first, macOS second. On macOS, application commands use Cmd. Terminal control keys always keep Ctrl. Application commands avoid the readline letters (Ctrl A, B, C, D, E, F, N, P, R, T, U, W), so the shell keeps them and the app uses the Shift variant.

| Action | Linux, Windows | macOS |
|---|---|---|
| Command palette | Ctrl K | Cmd K |
| New host | Ctrl Shift N | Cmd N |
| New session tab | Ctrl Shift T | Cmd T |
| Close tab | Ctrl Shift W | Cmd W |
| Next, previous tab | Ctrl Tab, Ctrl Shift Tab | Ctrl Tab, Ctrl Shift Tab |
| Go to tab 1 to 9 | Ctrl 1 to 9 | Cmd 1 to 9 |
| Quick connect (v0.2) | Ctrl Shift O | Cmd Shift O |
| Reconnect tab | Ctrl Shift R | Cmd Shift R |
| Snippet runner (v0.2) | Ctrl Shift S | Cmd Shift S |
| Find in scrollback | Ctrl Shift F | Cmd F |
| SFTP panel show or hide | Ctrl Shift M | Cmd Shift M |
| Sidebar show or hide | Ctrl Shift B | Cmd Shift B |
| Copy, paste in terminal | Ctrl Shift C, Ctrl Shift V | Cmd C, Cmd V |
| Terminal font size | Ctrl =, Ctrl -, Ctrl 0 | Cmd =, Cmd -, Cmd 0 |
| Lock vault | Ctrl Shift L | Cmd Shift L |
| Settings | Ctrl , | Cmd , |
| Move focus between regions | F6, Shift F6 | F6, Shift F6 |
| Close palette or dialog | Esc | Esc |
| Palette: move, run, run in new tab | Up, Down, Enter, Shift Enter | same |
| SFTP: rename, delete, select all | F2, Delete, Ctrl A | F2, Delete, Cmd A |

- Ctrl C copies when the terminal has a selection and sends an interrupt otherwise.
- Ctrl K opens the palette even when the terminal has focus (question 2). The palette action "Send Ctrl K to terminal" is always available.
- Esc goes to the terminal when it has focus and no overlay is open. F6 cycles through sidebar, tab bar, terminal, SFTP panel and status bar.

## 7. Component inventory

| Component | Used for | Tokens |
|---|---|---|
| AppShell | Window frame and region dividers | bg.0, border.subtle |
| Sidebar | Navigation column | bg.1, border.subtle, text.secondary |
| NavItem | Sidebar link, 36 px | text.secondary; hover bg.3 and text.primary; count in text.muted |
| GroupRow | Folder toggle, 32 px | text.secondary; text.primary on hover |
| HostRow | Host with status, 40 px | label text.primary, address mono text.muted, hover bg.3, active accent.subtle with 2 px accent bar |
| StatusDot | Connection state, 8 px | success, info, warning, danger; offline is an outline in text.muted |
| SessionTab | Tab with state and activity | bg.2 when active, bg.1 bar, text.secondary, accent underline, info activity dot |
| TerminalView | Terminal surface and per-session toolbar (36 px) | terminal.*, monoTerminal; toolbar bg.2, border.subtle |
| SftpPanel | Remote file browser, 320 px | bg.1, border.subtle; rows text.primary, accent.subtle when selected, bg.3 hover |
| TransferRow | Progress and status | surface.default, accent fill on bg.3 track, meta in text.muted mono |
| Button primary | Main action | accent.default, accent.on, hover accent.hover, focus ring |
| Button ghost | Secondary action | border.default, text.secondary, hover bg.3 |
| Button danger | Destructive action after a named confirmation | danger text and outline on surface.default; never a filled danger button |
| IconButton | Icon-only action, 28 px (44 px on phone) | text.secondary, hover bg.3, tooltip with a Kbd hint (surface.default, border.default, monoSmall 11) |
| Input, toggle, checkbox | Text fields and settings controls | surface.default, border.strong, text.primary, placeholder text.muted; accent when a toggle is on; focus ring |
| Palette, PaletteItem | Command surface and result rows | surface.raised, border.default, elevation 2, radius 12; accent.subtle bar when selected |
| Dialog, SlideOver | Modal decisions; 480 px editors | surface.raised or surface.default, border.default, elevation 2, scrim |
| Banner | Persistent state | warning, danger, info or success subtle backgrounds, text.primary, status icon |
| Toast | Transient feedback | surface.raised, elevation 1 |
| Fingerprint | Key fingerprint block | bg.3, monoSmall, text.primary, Copy ghost button |
| ProgressBar | Transfers, password strength, re-encryption | bg.3 track, accent fill |
| Chip | Tags | bg.3, text.secondary, caption, radius full |
| EmptyState | Zero data | heading text.primary, body text.secondary, one button |
| ScopeTag | "v0.2" marker on items outside the current release | text.muted, border.default, 11 px label, radius 4 |
| PhoneTabBar | Bottom navigation, 56 px | bg.1, text.muted, accent for the active tab |
| AccessoryRow | Phone terminal key row with scrolling and edge fades (section 8) | bg.1, border.subtle; edge fades in bg.1 |
| AccessoryKey | Terminal key on phone, 44 px | surface.default, border.default, text.primary mono; armed state uses accent and on-accent |

## 8. Phone layout (forward reference, M3)

- Single column below 600 px. From top: header 56 px (session list, session name, state line, SFTP, more), terminal filling the rest, accessory row 52 px, tab bar 56 px plus the bottom safe area.
- **Accessory row.** Ten keys, in this order: Esc, Tab, Ctrl, Alt, Left, Down, Up, Right, Pipe, Tilde. Each key is 44 x 44 px. Thin dividers separate the modifiers, the arrows and the symbols. Ctrl is sticky: one tap arms it for the next key, and the key shows accent while armed.
- **Scrolling.** The row scrolls sideways inside its own box. The ten keys do not fit below 600 px, so the row is scrollable at every phone width. It opens at the left with Esc visible, and it stops with Tilde fully visible.
- **Edge fades.** A 28 px fade in the row background marks each edge where keys continue. The right fade shows at the start. The left fade appears once the row has scrolled, and it hides again at the start. The fades sit over the keys at the edges and pass taps through, so every key keeps its full 44 px target.
- **Keyboard focus.** A key that receives focus scrolls fully into view, with 32 px clearance from each edge.
- **No sideways page scroll.** The page never scrolls sideways. Horizontal overscroll stays inside the row.
- Keyboard open: the tab bar slides away and the accessory row rests on the keyboard's top edge. The mockup shows the keyboard-closed state, with the row directly above the tab bar.
- Tab bar: Hosts, Sessions, Keys, Settings. The active tab is accent-colored and carries `aria-current`.
- SFTP opens full screen from the header; the transfer list is a bottom sheet. Snippets open from the header menu and the Hosts tab (v0.2). The palette is not offered.
- Terminal text is 12 px by default (10 to 20 in settings). No custom gestures beyond system selection and scrolling.

## 9. Accessibility

- **Contrast.** `check-contrast.mjs` checks 97 pairs per theme. Every text pair meets 4.5:1 on every background layer, surface, tint and terminal slot. The lowest text pair is the light-theme accent on bg.0 at 4.69:1. In the dark theme the lowest is muted text on the raised surface at 4.88:1. Focus and control boundaries meet 3:1; the lowest is the dark control border on the raised surface at 3.54:1.
- **Terminal palette.** Every ANSI slot meets 4.5:1 against the terminal background in both themes. In the light theme, "white" is therefore a dark gray. This favors readable text over exact ANSI appearance.
- **Focus.** A 2 px ring in `focus` with a 2 px offset, drawn outside the element and never removed. Fields show focus on their border as well.
- **Color is never the only signal.** Status is a dot plus a label. Errors use an icon plus text. Selected rows use a bar, a background and `aria-selected`.
- **Reduced motion.** Durations drop to 0 and transforms are removed. The progress bar updates in steps. Loading states use text ("Connecting") before any spinner.
- **Targets.** 44 px on phone for keys, tabs and header buttons. Desktop pointer targets are at least 28 px, and every action has a keyboard path.
- **Dialogs.** Focus is trapped and restored on close. The default focus is the safe action: Cancel, Close or Skip.
- **Screen readers.** Landmarks for navigation, the terminal (region), the SFTP panel (complementary) and the status bar. Connection changes go to a polite live region; the host-key block uses an assertive one. Terminal output is not read line by line.
- **Scrollable key row.** The keys are buttons and take focus in order. The edge fades are decorative and are not announced.
- **Secrets in the UI.** The master password and the recovery code cross the webview as JavaScript strings. Copying the code to the clipboard places it outside Betterm's control. Both are known gaps in `THREAT_MODEL.md`, not controls.
- **Text size.** Layouts hold at 125% of system text size. Long host names and paths truncate with an ellipsis, and the full value appears in a tooltip or the detail view.

## 10. Deliberately not copied

- The reference product's name, logo, brand colors, icon artwork, illustrations and exact copy. Betterm's accent is a rust tone, and every icon is drawn for this project on a 24 grid.
- Account-first onboarding, cloud-first defaults, upsell and plan surfaces, marketing-style empty states, generative features, and telemetry prompts. Any reporting stays opt-in (`ARCHITECTURE.md`, question 23).
- Kept as conventions, since they are interaction patterns and not brand: a left host sidebar, session tabs, a collapsible SFTP side panel, Ctrl K for the palette, and an accessory key row on phone.

## 11. Open questions

Question numbers stay stable because `ARCHITECTURE.md` cites questions 3 and 12. Questions 1, 4 and 6 are answered and removed. Question 1 (sidebar scope) is answered by section 3. Question 4 (recovery code format) is answered by ADR 0006. Question 6 (conflict default) is answered by ADR 0007: no version wins automatically.

**2. Ctrl K against the shell.** Readline uses Ctrl K for kill-to-end-of-line. Proposed: the palette wins on Linux and Windows, with the "Send Ctrl K to terminal" action and a setting as the escape hatch.

**3. Lock and sessions.** In v0.1, locking the vault closes the open SSH and SFTP sessions, and section 5.3 follows that (ADR 0011, ruling 3A). The auto-lock trigger is Implemented (M1, local vault): 15 minutes by default, with the timing choice open until the Settings screen ships. The user's lock and the auto-lock both close the sessions before they lock, because the UI that shows their tabs leaves the screen when the vault locks. Still open: the v0.2 setting that may keep sessions open on lock, to be decided before M2 ships (`ARCHITECTURE.md` question 16).

**5. Palette scope.** The full palette is specified here. M1 ships the shell with host, key and action search. Snippet search arrives with v0.2 (M2). M4 adds the polish listed in `ARCHITECTURE.md`.

**7. Snippet run mode.** Default for snippets without variables: "Run now" or "Insert only". Decide before the v0.2 runner is built.

**8. Light theme in v0.1.** Tokens are complete for both themes. Screens were reviewed in dark only.

**9. Quick connect.** Quick connect is v0.2 (M2). Open: whether a quick-connect session saves its host (`ARCHITECTURE.md` question 27). The choice changes what appears in the sidebar.

**10. Port forwarding screens.** The sidebar entry is in the mockup with a v0.2 tag, but no screen is specified. Design the list, the rule editor and the running state before M2 starts.

**11. Server sync screens.** Not designed: the OPAQUE account login, registration with email verification, session expiry, the quota display and the server-unreachable state. Error copy must not reveal whether an account exists (ADR 0008). Design before M2 starts.

**12. Header fork and key-parameter screens.** Concurrent writes can leave two header files for one vault (ADR 0006, Header fork; Decided, M1 for folder vaults). The client refuses further writes, reports the fork and asks for the master password. The password selects the candidates: the headers whose password slot unwraps with it and whose header MAC verifies after that unwrap. Among the candidates, the header with the higher header_revision wins, and when two candidates have the same header_revision, the header whose writer identifier sorts higher wins. The other candidates are archived under headers/archive/ with their own names, and headers that are not candidates are kept as they are and reported to the user. If no header is a candidate, the password opens nothing and nothing is archived. The user re-applies a lost password change or rotation by hand. The screens are not designed yet, and they are needed before M1 ships. Also open: a header whose key-stretching parameters differ from the ones pinned on the device. That is a hard error that needs explicit confirmation (ADR 0005). The OPAQUE key-stretching set is Proposed (ADR 0005). It must be confirmed before M2 ships, with the phone check before v0.3. The rollback choice is specified in 5.14.

## 12. Layout conventions

The layout and keyboard conventions for the desktop window, with their status and screen, are in `docs/design/ux-conventions.md`, which also holds the shortcut table for Mod (Cmd on macOS, Ctrl elsewhere). This section summarizes the window regions. Labels follow rule 15 of the root rules file. The opening status line of this document says no screen is implemented yet. The labels below mark the desktop shell as Implemented (SSH slice), so that status line needs an update when the maintainer agrees.

- **Hosts area (5.1).** The search field, the group listing and the group names are Implemented (SSH slice). The labelled New host button with its chevron menu (New host, Import hosts, New group) is Planned (M1). Quick connect, in the palette and the hosts context menu, is Planned (M2).
- **Tab bar (5.9).** Tabs with a status dot, a close control and an activity dot are Implemented (SSH slice). A host picker on the plus control is Planned (M1). Today the plus control opens the palette.
- **Terminal header (4).** The address is Implemented (SSH slice). The host name in the header is Planned (M1). The search icon and the SFTP panel toggle are Planned (M2). The more menu is Planned (M1).
- **Status bar (4).** The connection state and the session time are Implemented (SSH slice). Encoding and terminal size are Planned (M1). Latency is Planned (M2).
- **Command palette (5.11).** The shell is Implemented (SSH slice). The palette action that sends Ctrl K to the terminal is Planned (M1). Recent items and the rest of the polish are Planned (M4).
- **Window (3).** Workspaces, split view, focus mode and command broadcast are Planned (M2). The SFTP side panel is Planned (M2) for its contents and toggle. Dual-pane SFTP is Planned (M4).

The Shift variants of the shell keys on Linux and Windows, and the SFTP toggle key, are open conflicts in `docs/design/ux-conventions.md`. Section 6 of this document is unchanged.
