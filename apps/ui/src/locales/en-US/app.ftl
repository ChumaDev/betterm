# UI strings for Betterm. en-US is the source of truth (ADR 0010).
# Message IDs are lowercase with hyphens. An attribute is written as id.attribute.
# Every ID must exist in ru with the same placeholders.
# Placeholders: { $host } is a host's display name. Addresses and fingerprints are data and are not in this file.

app-name = Betterm

## Sidebar and host list (docs/DESIGN.md sections 3 and 5.1)

sidebar-label = Navigation
search-hosts-label = Search hosts
search-hosts-placeholder = Search hosts
hosts-heading = Hosts
hosts-group-ungrouped = Ungrouped
hosts-empty-title = No hosts yet.
hosts-no-match = No hosts match "{ $query }".
host-status-connected = Connected
host-status-blocked = Blocked
host-status-offline = Not connected
nav-keychain = Keychain
nav-known-hosts = Known hosts
nav-settings = Settings
tag-planned = Planned (M1)

## Actions

action-new-host = New host
action-new-tab = New tab
action-close-tab = Close tab
action-connect = Connect
action-reconnect = Reconnect
action-hide-sidebar = Hide sidebar
action-show-sidebar = Show sidebar
action-remove-host = Remove host
action-cancel = Cancel
action-close = Close
action-retry = Retry
action-copy = Copy
action-clear-search = Clear search
action-trust-and-connect = Trust and connect
action-save-host = Save host
action-keep-editing = Keep editing
action-discard-changes = Discard changes

## Session tabs and status bar (docs/DESIGN.md sections 5.9 and 4)

tabs-label = Sessions
tab-close-label = Close { $host }
tab-new-output = New output
state-connecting = Connecting
state-connected = Connected
state-closed = Disconnected
state-error = Failed
state-blocked = Blocked
state-blocked-tab = Blocked: host key changed
status-label = Session status
status-no-session = No session
status-session-time-label = Session time

## Terminal (docs/DESIGN.md sections 5.9 and 4)

terminal-label = Terminal, { $host }
terminal-banner-connecting = Connecting to { $host }…
terminal-banner-closed = The remote host closed the connection. Scrollback is kept. Input stays off until you reconnect.

## Empty session (docs/DESIGN.md section 5.1)

empty-title = No session open.
empty-body = Pick a host in the sidebar, or press Ctrl K to search hosts and actions.

## Planned screens (docs/DESIGN.md section 5.15)

planned-keychain-title = Keychain
planned-keychain-body = Keys and identities will be stored in your encrypted vault. This screen is planned for M1 and does nothing yet.
settings-sync-title = Sync folder
settings-sync-body = Betterm syncs this vault through a folder that a sync service keeps in step, such as Syncthing, iCloud Drive or Dropbox. Each device sets its own folder. The path is kept on this device and is never part of the vault.
sync-folder-label = Folder path
sync-folder-none = No sync folder is set on this device.
sync-folder-read-failed = Betterm could not read the saved sync folder.
sync-folder-save = Save folder
sync-folder-saved = The sync folder is saved.
sync-now = Sync now
sync-busy = Working…
sync-result = Sent { $sent }, received { $received }, refused { $refused }, waiting { $waiting }.
sync-result-no-header = The folder holds no header that this vault can use yet.
sync-auto-result = Automatic sync: sent { $sent }, received { $received }, refused { $refused }, waiting { $waiting }.
sync-auto-failed = The last automatic sync did not finish. { $reason } Betterm tries again on its own.
sync-auto-none = Automatic sync has not run yet. It runs while the vault is open and a sync folder is set.
sync-join-title = Join from the folder
sync-join-body = On a new device, give the sync folder of this vault, its recovery code and a new master password. Then use Sync now in Settings to receive the records.
sync-join-code = Recovery code
sync-join-password = New master password
sync-join-submit = Join
sync-restore-title = Restore from the folder
sync-restore-body = Use this on a device that has this vault but lost its master password. Enter the recovery code and a new master password. The records stay, and only the password changes.
sync-restore-submit = Restore
sync-error-unreachable = The folder cannot be read or written right now. Nothing changed.
sync-error-integrity = The folder holds data that does not match this vault. Nothing was applied.
sync-error-recovery-invalid = The recovery code does not open this vault.
sync-error-vault-exists = A vault already exists on this device, so nothing was joined.
sync-error-vault-locked = Unlock the vault first.
sync-error-vault-absent = There is no vault on this device yet.
sync-error-invalid-input = Enter a folder path.
sync-error-not-implemented = Joining from a folder is not available in this build.
sync-error-unknown = Something went wrong. Nothing changed.
settings-language-title = Language
settings-language-body = Betterm follows the system language unless you choose one here. The choice is kept on this computer.
settings-language-label = Interface language
settings-language-system = System default
language-name-en-us = English
language-name-ru = Русский

## Known hosts (docs/DESIGN.md sections 5.13 and 5.8)

known-title = Known hosts
known-intro = Betterm saves each host key you trust, with the date. A connection that presents a different key is blocked until you reset the saved key.
known-empty-title = No known hosts yet
known-empty-body = Betterm saves a host key here the first time you trust it.
known-col-host = Host
known-col-fingerprint = Fingerprint
known-col-first-verified = First verified
known-col-last-used = Last used
known-col-status = Status
known-status-current = Current
known-status-replaced = Replaced { $date }
known-copy-fingerprint = Copy fingerprint
known-action-reset = Reset saved key
known-action-remove = Remove
known-action-reset-for = Reset saved key for { $host }
known-action-remove-for = Remove saved key for { $host }
known-reset-title = Reset the saved key for { $host }?
known-reset-body = The key saved on { $date } stays in the list as replaced. The next connection to { $host } asks you to verify the key the server presents before Betterm sends any credentials.
known-reset-type = Type { $host } to confirm.
known-reset-confirm = Reset saved key
known-remove-title = Remove the saved key for { $host }?
known-remove-body-current = The next connection to { $host } asks you to verify its key again.
known-remove-body-replaced = This key was replaced, so no connection uses it. Removing it only clears the history.
known-remove-confirm = Remove
known-gone = That saved key no longer exists. The list has been refreshed.
known-load-failed = The saved keys could not be loaded. Try again.

## Conflict review (docs/DESIGN.md section 5.14)

fork-banner-count = { $count ->
    [one] { NUMBER($count) } conflict needs review
   *[other] { NUMBER($count) } conflicts need review
}
action-review = Review
fork-title = Review conflicts
fork-intro = Two devices changed these items. Choose the version to keep. Each version is shown as it was saved, and nothing is merged.
fork-list-label = Conflicts
fork-item = { $kind }: conflict { $index }
fork-version = Version { $index }
fork-field-secret = stored, not shown
fork-deleted = This version deletes the item.
fork-use = Use this version
fork-loading = Loading…
fork-empty = No conflicts need review.
fork-load-failed = The conflicts could not be loaded. Try again.
fork-kind-group = Group
fork-kind-host = Host
fork-kind-identity = Identity
fork-kind-ssh-key = SSH key
fork-kind-snippet = Snippet
fork-kind-known-host = Known host
fork-kind-port-forward = Port forward
fork-kind-setting = Setting
fork-kind-other = Item
fork-delete-title = Delete { $item }?
fork-delete-body = The item is removed. Every version stays in its history.
fork-field-name = Name
fork-field-hostname = Address
fork-field-port = Port
fork-field-tags = Tags
fork-field-username = Username
fork-field-group = Group
fork-field-key = Key
fork-field-auth = Authentication
fork-field-label = Label
fork-field-ssh-key = SSH key
fork-field-password = Password
fork-field-pem = Private key
fork-field-passphrase = Passphrase
fork-field-body = Body
fork-field-algorithm = Algorithm
fork-field-public-key = Public key
fork-field-fingerprint = Fingerprint
fork-field-first-seen = First verified
fork-field-last-verified = Last verified
fork-field-replaced-at = Replaced
fork-field-host = Host
fork-field-kind = Kind
fork-field-bind-address = Bind address
fork-field-bind-port = Bind port
fork-field-target-host = Target host
fork-field-target-port = Target port
fork-field-value = Value
fork-auth-prompt = Prompt
fork-auth-agent = Agent
fork-auth-password = Password
fork-auth-key = Private key
fork-forward-local = Local
fork-forward-remote = Remote
error-fork-changed = The versions changed while you were reviewing them. Nothing was changed. Review the current versions, then choose again.

## Host-key verification (docs/DESIGN.md sections 5.7 and 5.8)

host-key-title = Verify the host key for { $host }.
host-key-body = Betterm has not connected to this server before. Compare the fingerprint below with the one from your server administrator or the server console.
host-key-label-host = Host
host-key-label-fingerprint = Fingerprint (SHA256)
host-key-changed-title = Host key changed for { $host }.
host-key-changed-body = The server presented a different key than the one Betterm saved for this host. A reinstall can cause this. It can also mean the connection is being intercepted. Betterm stopped the connection and sent no credentials.
host-key-changed-label-presented = Presented fingerprint
host-key-changed-close = Close
host-key-changed-review = Review known host

## Add host (docs/DESIGN.md section 5.5)

add-host-title = New host
field-name = Label
field-hostname = Address
field-hostname-hint = Host name or IP address
field-port = Port
field-username = Username
field-group = Group
field-group-hint = Choose a group or type a new one
field-tags = Tags
field-tags-hint = Press Enter to add a tag
tag-remove = Remove tag { $tag }
field-auth = Authentication
auth-password = Password
auth-key = Private key
field-password = Password
field-key = Private key text
field-key-hint = Paste the whole key, including the BEGIN and END lines.
field-passphrase = Key passphrase (optional)
field-passphrase-hint = Leave empty for a key without a passphrase.
error-name-required = Enter a label for this host.
error-address-required = Enter a host name or an IP address.
error-port-range = Use a number from 1 to 65535.
error-username-required = Enter a username.
error-password-required = Enter a password.
error-key-required = Paste the private key text.
error-key-format = This does not look like a private key. Paste the whole key, from the BEGIN line to the END line.
add-host-discard-title = Discard changes?
add-host-discard-body = The host you were entering is not saved.

## Remove host (docs/DESIGN.md section 5.13)

remove-host-title = Remove { $host }?
remove-host-body = Betterm forgets this host and its saved credentials. Open tabs stay connected.

## Failures (docs/DESIGN.md section 5.9)

error-auth-failed = The server rejected the saved credentials for { $host }. Check them, then retry.
error-unreachable = Could not reach { $host }. Check the address and the network, then retry.
error-host-key-changed = The host key for { $host } changed. Betterm stopped the connection and sent no credentials.
error-host-key-rejected = The host key for { $host } was rejected. Betterm did not send credentials.
error-session-closed = The session is closed.
error-not-found = That host no longer exists.
error-invalid-input = Some values are not valid. Check the form and try again.
error-not-implemented = This action is not available in this build.
error-unknown = Betterm could not complete this action. Try again.

## Command palette (docs/DESIGN.md section 5.11)

palette-label = Command palette
palette-placeholder = Search hosts and actions
palette-results-label = Results
palette-group-hosts = Hosts
palette-group-actions = Actions
palette-empty = No matches for "{ $query }".
palette-suggest-new-host = New host named "{ $query }"
palette-footer-move = Move
palette-footer-run = Run
palette-footer-new-tab = Run in new tab
palette-footer-close = Close

## Lock screen, sync and rotation (Planned, M1; kept for the vault screens)

lock-title = Locked vault
lock-password-label = Master password
lock-unlock-button = Unlock

sync-pending-count = { $count ->
    [one] { NUMBER($count) } change waiting to sync
   *[other] { NUMBER($count) } changes waiting to sync
}

rotation-help-text = Creates a new recovery code and re-encrypts the vault. Old codes stop working. Copies of old ciphertext held by a backend or backup stay readable with the old key.

## Key names (the palette footer and menus)

key-enter = Enter
key-shift-enter = Shift Enter
key-escape = Esc
key-up = ↑
key-down = ↓

## Hosts, quick connect, menus, terminal header and status bar (docs/DESIGN.md sections 4, 5.1 and 5.9)

hosts-toolbar-label = Host actions
hosts-new-options-label = More ways to add a host
host-more-label = Actions for { $host }
action-new-group = New group
action-quick-connect = Quick connect
action-copy-address = Copy address
action-new-tab-menu = New tab options
tag-planned-m2 = Planned (M2)

quick-connect-title = Quick connect
quick-connect-note = Quick connect does not save the host. Betterm keeps the address and the password you type in memory for this connection only, and forgets them once the connection opens or fails.
quick-connect-field = Address
quick-connect-hint = Format: user@host, or user@host:port. For example deploy@10.0.4.11.
quick-connect-password = Password (optional)
quick-connect-password-hint = Leave empty to try without a password. Key sign-in is not available in Quick connect.
quick-error-format = Enter the address as user@host, or as user@host:port.
quick-error-user = Enter a user name before the @ sign.
quick-error-host = Enter a host name or an IP address after the @ sign. An IPv6 address goes in square brackets.
quick-error-port = Use a number from 1 to 65535 after the colon.

host-picker-title = Choose a host
host-picker-body = The host opens in a new tab.
host-picker-empty = No hosts yet. Add a host first, then open it in a tab.

term-search-label = Search output
term-sftp-label = SFTP panel
term-more-label = More actions
status-size = { $cols } × { $rows }
status-size-label = Terminal size
status-encoding-label = Text encoding
status-latency-label = Latency

## Host tags and the tag filter (docs/DESIGN.md section 5.1)

tags-filter-label = Filter hosts by tag
tag-filter-clear = Clear tag filter
hosts-no-tag-match = No hosts have the tag "{ $tag }".

## Editing a host (docs/DESIGN.md section 5.5)

action-edit-host = Edit host
edit-host-title = Edit host
edit-host-discard-body = The changes to this host are not saved.
field-password-keep = Keep the saved secret
field-key-keep = Keep the saved key

## Importing from the OpenSSH config (docs/DESIGN.md section 5.6)

action-import-ssh-config = Import from SSH config
import-result-title = Import from SSH config
import-added = { $count ->
    [one] Added { NUMBER($count) } host.
   *[other] Added { NUMBER($count) } hosts.
}
import-none = No new hosts were added.
import-skipped-heading = Skipped entries
skip-no-hostname = This entry has no host name.
skip-passphrase-protected-key = Its key is protected by a passphrase. Add this host by hand.
skip-key-unreadable = Its key file cannot be read.
skip-include-not-supported = Include lines are not supported yet.
skip-match-not-supported = Match blocks are not supported yet.
skip-unknown = This entry was skipped.

## SFTP side panel (docs/DESIGN.md section 5.10)

sftp-title = Files
sftp-panel-label = SFTP panel for { $host }
sftp-breadcrumb-label = Folder path
sftp-files-label = Files in this folder
sftp-opening = Opening the file connection…
sftp-loading = Loading the folder…
sftp-empty = This folder is empty.
sftp-open-folder-hint = Double-click to open
sftp-parent = Parent
sftp-action-new-folder = New folder
sftp-action-upload = Upload
sftp-upload-dialog-title = Choose a file to upload
sftp-download-dialog-title = Save the file as
sftp-row-download = Download
sftp-row-rename = Rename
sftp-row-delete = Delete
sftp-new-folder-title = New folder
sftp-rename-title = Rename { $name }
sftp-name-label = Name
sftp-name-required = Enter a name.
sftp-delete-title = Delete { $name }?
sftp-delete-folder-body = Only an empty folder can be deleted. Remove its contents first. This cannot be undone.
sftp-delete-file-body = The file is removed from the server. This cannot be undone.
sftp-unavailable = The file panel needs a saved host.
action-create-folder = Create folder
action-rename = Rename
action-delete = Delete
action-refresh = Refresh

## SFTP failures (docs/DESIGN.md section 5.10). The copy names no file, because the detail is null by contract.

error-sftp-failed = The file operation did not finish on the server. Check the folder, then try again.
error-sftp-folder-not-removed = The folder was not removed. Only an empty folder can be deleted. Empty it, then try again.
error-path-exists = An item with this name already exists here. Choose another name.
error-permission-denied = The server does not allow this for your account. Choose another folder.
error-sftp-closed = The file connection is closed. Open the panel again to reconnect.
error-invalid-path = That name or path is not valid. Remove any slash from the name, then try again.

## Vault: create, unlock, restore and lock (docs/DESIGN.md sections 5.2 to 5.4)
## The copy says plainly that the master password and the recovery code are the only way back into the vault.

create-title = Create your vault
create-intro = Your master password and recovery code are the only way back into this vault. Betterm cannot reset either one for you.
vault-password-label = Master password
vault-password-hint = At least 12 characters.
vault-confirm-label = Confirm master password
action-create-vault = Create vault
action-creating-vault = Creating vault…
recovery-title = Save your recovery code
recovery-intro = Betterm shows this code once and does not keep a copy. Together with your master password, it is the only way back into this vault. Store it somewhere safe before you continue.
recovery-code-label = Recovery code
recovery-copied = Recovery code copied.
recovery-copy-failed = Could not copy the code. Select it and copy it by hand.
recovery-stored-label = I stored the recovery code
recovery-stored-required = Confirm that you stored the recovery code before you continue.
action-continue = Continue
unlock-intro = Enter your master password to unlock the vault.
action-unlocking = Unlocking…
action-restore-with-code = Restore with recovery code
restore-title = Restore with recovery code
restore-intro = Enter the recovery code from when you created the vault, then choose a new master password. The recovery code does not change.
recovery-code-hint = Hyphens and spaces are optional.
restore-password-label = New master password
restore-confirm-label = Confirm new master password
action-restore-vault = Restore vault
action-restoring = Restoring…
action-back-to-unlock = Back to unlock
action-restore-from-folder = Restore from the sync folder instead
action-back = Back
action-join-existing-vault = Join an existing vault
action-joining = Joining…
join-folder-label = Sync folder
join-folder-hint = The full path to the folder that holds this vault, on this computer.
join-folder-required = Enter the path to the sync folder.
action-lock-vault = Lock vault
error-password-too-short = Use at least 12 characters for the master password.
error-password-mismatch = The two passwords do not match.
error-master-password-required = Enter the master password.
error-recovery-code-required = Enter the recovery code.
error-recovery-code-typing = This recovery code has a typing error. Check each group.
error-vault-locked = The vault is locked. Unlock it to continue.
error-vault-absent = No vault exists yet. Create one to continue.
error-vault-exists = A vault already exists. Unlock it instead.
error-vault-busy = Betterm is already using this vault in another window. Close it there and try again. Nothing was changed.
error-wrong-password = Could not unlock with this password.
error-recovery-invalid = That recovery code does not match this vault.
error-vault-integrity = Betterm could not verify this vault, so it did not open it. Nothing was changed. Check the vault folder, then try again.
error-vault-fork = Two versions of this item differ. Betterm kept both and changed nothing. Review the conflicts to choose one.
error-vault-io = Betterm could not read or write the vault. Check that its folder is available, then try again.
