# UI strings for Betterm. en-US is the source of truth (ADR 0010).
# Message IDs are lowercase with hyphens. An attribute is written as id.attribute.
# Every ID must exist in ru with the same placeholders.

## Lock screen (docs/DESIGN.md, section 5.3)

lock-title = Locked vault
lock-password-label = Master password
lock-unlock-button = Unlock

## Changed host key (docs/DESIGN.md, section 5.8)

host-key-changed-title = Host key changed for { $host }.
host-key-changed-body = The server presented a different key than the one saved on { $savedDate }. A reinstall can cause this. It can also mean the connection is being intercepted. Betterm stopped the connection and sent no credentials.
host-key-changed-close = Close
host-key-changed-review = Review known host

## Sync (docs/DESIGN.md, section 5.14)

sync-pending-count = { $count ->
    [one] { NUMBER($count) } change waiting to sync
   *[other] { NUMBER($count) } changes waiting to sync
}

## Recovery code rotation (docs/DESIGN.md, section 5.15)

rotation-help-text = Creates a new recovery code and re-encrypts the vault. Old codes stop working. Copies of old ciphertext held by a backend or backup stay readable with the old key.

## Settings (docs/DESIGN.md, section 5.15)

settings-language-stub = Language override (Planned, M1)
