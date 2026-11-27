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

## Planned screens (docs/DESIGN.md sections 5.13 and 5.15)

planned-keychain-title = Keychain
planned-keychain-body = Keys and identities are stored in the encrypted vault. The vault arrives in M1.
planned-known-hosts-title = Known hosts
planned-known-hosts-body = Hosts are added the first time you verify them. The list arrives with the vault in M1.
planned-settings-title = Settings
planned-settings-body = Settings are saved with the vault, so they arrive in M1.
settings-language-stub = Language override (Planned, M1)

## Host-key verification (docs/DESIGN.md sections 5.7 and 5.8)

host-key-title = Verify the host key for { $host }.
host-key-body = Betterm has not connected to this server before. Compare the fingerprint below with the one from your server administrator or the server console.
host-key-label-host = Host
host-key-label-fingerprint = Fingerprint (SHA256)
host-key-changed-title = Host key changed for { $host }.
host-key-changed-body = The server presented a different key than the one Betterm saved for this host. A reinstall can cause this. It can also mean the connection is being intercepted. Betterm stopped the connection and sent no credentials.
host-key-changed-label-presented = Presented fingerprint
host-key-changed-close = Close

## Add host (docs/DESIGN.md section 5.5)

add-host-title = New host
add-host-memory-note = Hosts are kept in memory for this session. They are not saved to disk yet.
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
action-import-hosts = Import hosts
action-new-group = New group
action-quick-connect = Quick connect
action-copy-address = Copy address
action-new-tab-menu = New tab options
tag-planned-m2 = Planned (M2)

quick-connect-title = Quick connect
quick-connect-note = Quick connect does not save the host. Betterm creates a temporary record for this connection and removes it once the connection opens.
quick-connect-field = Address
quick-connect-hint = Format: user@host, or user@host:port. For example deploy@10.0.4.11.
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

sftp-placeholder-title = SFTP panel
sftp-placeholder-body = The file panel arrives in M2. Its shortcut shows and hides this place.
