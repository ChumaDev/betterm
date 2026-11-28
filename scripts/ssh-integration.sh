#!/usr/bin/env bash
# Runs the ignored betterm-ssh and betterm-sftp integration tests against a throwaway OpenSSH server.
#
# Run as root. The script creates the test user bmtest with its password, an ed25519 key pair, an encrypted
# ed25519 key pair, and a second key pair that the server does not list. It makes a host key and writes an sshd
# configuration with the sftp subsystem. All of these live in a fixture directory:
# $BETTERM_SSH_FIXTURE_DIR when it is set (CI sets it), otherwise a new directory from mktemp. The directory is
# not removed on exit, so a second run reuses the keys. It starts sshd on 127.0.0.1:2222, runs
# `cargo test -p betterm-ssh -p betterm-sftp -p betterm-core --locked -- --ignored`, and stops sshd on exit.
#
# The user bmtest and its password exist for these tests only. They are not real credentials, and nothing else
# uses them. The script is idempotent: a second run reuses the user and the keys, rewrites the configuration,
# and stops any sshd that an earlier run left behind.
set -euo pipefail

FIXTURE_DIR="${BETTERM_SSH_FIXTURE_DIR:-}"
if [[ -z "$FIXTURE_DIR" ]]; then
    FIXTURE_DIR="$(mktemp -d "${TMPDIR:-/tmp}/betterm-sshd.XXXXXX")"
fi
readonly FIXTURE_DIR
readonly SSH_PORT=2222
readonly TEST_USER="bmtest"
# Throwaway password for the test user only.
readonly TEST_PASSWORD="bm-test-pass"
readonly SSHD_BIN="/usr/sbin/sshd"
# The SFTP server that sshd starts for the "sftp" subsystem. OpenSSH installs it here on Debian and Ubuntu.
readonly SFTP_SERVER_BIN="/usr/lib/openssh/sftp-server"
readonly CONFIG="$FIXTURE_DIR/sshd_config"
readonly PID_FILE="$FIXTURE_DIR/sshd.pid"
readonly LOG_FILE="$FIXTURE_DIR/sshd.log"
readonly CLIENT_KEY="$FIXTURE_DIR/id_ed25519"
readonly HOST_KEY="$FIXTURE_DIR/ssh_host_ed25519_key"
# The encrypted client key is listed in authorized_keys. The unauthorized key is not, so the server refuses it.
readonly ENC_KEY="$FIXTURE_DIR/id_ed25519_encrypted"
readonly UNAUTH_KEY="$FIXTURE_DIR/id_ed25519_unauthorized"
# Throwaway passphrase for the encrypted test key only. ssh-keygen reads it from its command line, because it has
# no other input for this, so it is visible in the process list while ssh-keygen runs. The fixture is for CI and a
# throwaway container only.
readonly KEY_PASSPHRASE="bm-test-key-pass"
REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
readonly REPO_ROOT

# Stops the sshd that this fixture started. It checks that the process runs this config before it signals it, so
# a PID reused by another process is left alone.
stop_sshd() {
    if [[ ! -f "$PID_FILE" ]]; then
        return 0
    fi
    local pid
    pid="$(cat "$PID_FILE" 2>/dev/null || true)"
    if [[ -n "$pid" ]] && tr '\0' ' ' < "/proc/$pid/cmdline" 2>/dev/null | grep -q -F "$CONFIG"; then
        kill "$pid" 2>/dev/null || true
        local _attempt
        for _attempt in $(seq 1 50); do
            kill -0 "$pid" 2>/dev/null || break
            sleep 0.1
        done
    fi
    rm -f "$PID_FILE"
}

ensure_test_user() {
    if ! id -u "$TEST_USER" >/dev/null 2>&1; then
        useradd --create-home --shell /bin/bash "$TEST_USER"
    fi
    # The password goes to chpasswd on stdin, never on the command line.
    printf '%s:%s\n' "$TEST_USER" "$TEST_PASSWORD" | chpasswd
}

ensure_client_key() {
    if [[ ! -f "$CLIENT_KEY" || ! -f "$CLIENT_KEY.pub" ]]; then
        rm -f "$CLIENT_KEY" "$CLIENT_KEY.pub"
        ssh-keygen -q -t ed25519 -N "" -C "betterm-integration-test" -f "$CLIENT_KEY"
    fi
    chmod 600 "$CLIENT_KEY"
}

ensure_encrypted_key() {
    if [[ ! -f "$ENC_KEY" || ! -f "$ENC_KEY.pub" ]]; then
        rm -f "$ENC_KEY" "$ENC_KEY.pub"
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

ensure_host_key() {
    if [[ ! -f "$HOST_KEY" ]]; then
        ssh-keygen -q -t ed25519 -N "" -C "betterm-integration-host" -f "$HOST_KEY"
    fi
    chmod 600 "$HOST_KEY"
}

write_config() {
    cat > "$CONFIG" <<CONFIG_EOF
# Written by scripts/ssh-integration.sh on every run.
Port $SSH_PORT
ListenAddress 127.0.0.1
HostKey $HOST_KEY
PidFile $PID_FILE
AllowUsers $TEST_USER
AuthorizedKeysFile .ssh/authorized_keys
PasswordAuthentication yes
KbdInteractiveAuthentication no
PubkeyAuthentication yes
Subsystem sftp $SFTP_SERVER_BIN
PermitRootLogin no
StrictModes yes
UsePAM no
LogLevel INFO
# The test binaries open many connections at once. The default MaxStartups (10:30:100) drops
# unauthenticated connections past 10, which the tests see as Unreachable.
MaxStartups 100:30:200
# OpenSSH 9.8 and later penalise a source address that disconnects before authentication, and the tests do that on
# purpose (unknown host key, wrong password). The penalties then refuse later connections from 127.0.0.1, which the
# tests see as Protocol errors. OpenSSH 9.6 has no such option; main() removes this line when sshd rejects it.
PerSourcePenalties no
CONFIG_EOF
    chmod 600 "$CONFIG"
}

wait_for_port() {
    local _attempt
    for _attempt in $(seq 1 50); do
        if (exec 3<>"/dev/tcp/127.0.0.1/$SSH_PORT") 2>/dev/null; then
            return 0
        fi
        sleep 0.2
    done
    echo "sshd did not accept connections on 127.0.0.1:$SSH_PORT. See $LOG_FILE" >&2
    return 1
}

main() {
    if [[ "$(id -u)" -ne 0 ]]; then
        echo "scripts/ssh-integration.sh must run as root in the test container." >&2
        exit 1
    fi
    if [[ ! -x "$SSHD_BIN" ]]; then
        echo "$SSHD_BIN is missing. Install OpenSSH server to run the integration tests." >&2
        exit 1
    fi
    if [[ ! -x "$SFTP_SERVER_BIN" ]]; then
        echo "$SFTP_SERVER_BIN is missing. Install the OpenSSH SFTP server to run the SFTP tests." >&2
        exit 1
    fi

    install -d -m 700 "$FIXTURE_DIR"
    trap stop_sshd EXIT
    stop_sshd

    ensure_test_user
    ensure_client_key
    ensure_encrypted_key
    ensure_unauthorized_key
    install_authorized_key
    ensure_host_key
    write_config

    # sshd needs this directory for privilege separation.
    install -d -m 755 /run/sshd
    if ! "$SSHD_BIN" -t -f "$CONFIG" 2>/dev/null; then
        # The option is unknown to this OpenSSH. Drop it and keep the rest of the fixture.
        sed -i '/^PerSourcePenalties /d' "$CONFIG"
    fi
    "$SSHD_BIN" -t -f "$CONFIG"
    "$SSHD_BIN" -f "$CONFIG" -E "$LOG_FILE"
    wait_for_port

    export BETTERM_TEST_SSH_PORT="$SSH_PORT"
    export BETTERM_TEST_USER="$TEST_USER"
    export BETTERM_TEST_PASSWORD="$TEST_PASSWORD"
    export BETTERM_TEST_KEY_PATH="$CLIENT_KEY"
    export BETTERM_TEST_ENC_KEY_PATH="$ENC_KEY"
    export BETTERM_TEST_KEY_PASSPHRASE="$KEY_PASSPHRASE"
    export BETTERM_TEST_UNAUTH_KEY_PATH="$UNAUTH_KEY"
    BETTERM_TEST_HOME="$(getent passwd "$TEST_USER" | cut -d: -f6)"
    export BETTERM_TEST_HOME

    cd "$REPO_ROOT"
    cargo test -p betterm-ssh -p betterm-sftp -p betterm-core --locked -- --ignored
}

main "$@"
