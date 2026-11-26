# Messages for betterm-core (ADR 0010).
#
# This file is the source of truth. Write a new message here first, then add the same ID to
# every other locale. The fl!() macro checks each ID and each variable against this file at
# compile time. Message IDs are lowercase and hyphen-separated, with the area as the prefix.
# Counts use NUMBER(), so the locale formats the digits.

## Vault

vault-locked = The vault is locked. Unlock it with your master password to continue.
vault-unlock-failed = Betterm could not unlock the vault. Check the master password and try again.

## SSH host keys

ssh-host-key-unknown = Betterm has not seen the host key for { $host } before. Its fingerprint is { $fingerprint }. Check the fingerprint with the server's administrator before you trust this host.
ssh-host-key-changed = The host key for { $host } has changed, so Betterm has blocked this connection. Someone may be intercepting it. Confirm the new key with the server's administrator before you try again.

## Sync

sync-records-pending = { $count ->
    [one] { NUMBER($count) } change is waiting to sync.
   *[other] { NUMBER($count) } changes are waiting to sync.
}
sync-quota-exceeded = Your account has reached its storage limit. Free up space, then sync again.
sync-rate-limited = { $seconds ->
    [one] Too many requests. Sync will retry in { NUMBER($seconds) } second.
   *[other] Too many requests. Sync will retry in { NUMBER($seconds) } seconds.
}
sync-integrity-error = Sync stopped because a stored record failed its integrity check. Nothing was overwritten.
sync-failed = Sync could not finish. Try again later. If the problem continues, sign in again.
