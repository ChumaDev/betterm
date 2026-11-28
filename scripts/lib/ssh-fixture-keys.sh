# Client key pairs and authorized_keys for the SSH integration fixture. Sourced by scripts/ssh-integration.sh, which
# defines FIXTURE_DIR, TEST_USER, CLIENT_KEY, ENC_KEY, UNAUTH_KEY and PASSPHRASE_FILE, and sets KEY_PASSPHRASE through
# load_key_passphrase. Sourcing this file runs nothing.
# shellcheck shell=bash

# Reads the passphrase of the encrypted key from PASSPHRASE_FILE. On the first run it makes a random one, so the
# passphrase is never written into the repository.
load_key_passphrase() {
    if [[ ! -s "$PASSPHRASE_FILE" ]]; then
        (umask 077 && head -c 18 /dev/urandom | base64 -w0 | tr -d '/+=' > "$PASSPHRASE_FILE")
    fi
    chmod 600 "$PASSPHRASE_FILE"
    KEY_PASSPHRASE="$(cat "$PASSPHRASE_FILE")"
}

# True when the encrypted key exists and opens with the current passphrase.
key_opens_with_passphrase() {
    [[ -f "$ENC_KEY" && -f "$ENC_KEY.pub" ]] &&
        ssh-keygen -y -P "$KEY_PASSPHRASE" -f "$ENC_KEY" >/dev/null 2>&1
}

ensure_client_key() {
    if [[ ! -f "$CLIENT_KEY" || ! -f "$CLIENT_KEY.pub" ]]; then
        rm -f "$CLIENT_KEY" "$CLIENT_KEY.pub"
        ssh-keygen -q -t ed25519 -N "" -C "betterm-integration-test" -f "$CLIENT_KEY"
    fi
    chmod 600 "$CLIENT_KEY"
}

# The key is made once. A key that does not open with the current passphrase is replaced, so a changed passphrase
# cannot leave a stale key behind.
ensure_encrypted_key() {
    if ! key_opens_with_passphrase; then
        rm -f "$ENC_KEY" "$ENC_KEY.pub"
        # ssh-keygen takes the passphrase on its command line, so it is briefly visible in the process list.
        ssh-keygen -q -t ed25519 -N "$KEY_PASSPHRASE" -C "betterm-integration-encrypted" -f "$ENC_KEY"
    fi
    chmod 600 "$ENC_KEY"
}

ensure_unauthorized_key() {
    if [[ ! -f "$UNAUTH_KEY" || ! -f "$UNAUTH_KEY.pub" ]]; then
        rm -f "$UNAUTH_KEY" "$UNAUTH_KEY.pub"
        ssh-keygen -q -t ed25519 -N "" -C "betterm-integration-unauthorized" -f "$UNAUTH_KEY"
    fi
    chmod 600 "$UNAUTH_KEY"
}

install_authorized_key() {
    local home ssh_dir listed
    home="$(getent passwd "$TEST_USER" | cut -d: -f6)"
    ssh_dir="$home/.ssh"
    install -d -m 700 -o "$TEST_USER" -g "$TEST_USER" "$ssh_dir"
    # The plain and the encrypted client keys are listed. The unauthorized key is not.
    listed="$(mktemp)"
    cat "$CLIENT_KEY.pub" "$ENC_KEY.pub" > "$listed"
    install -m 600 -o "$TEST_USER" -g "$TEST_USER" "$listed" "$ssh_dir/authorized_keys"
    rm -f "$listed"
}
