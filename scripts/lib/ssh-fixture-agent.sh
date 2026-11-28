# An SSH agent for the integration fixture. Sourced by scripts/ssh-integration.sh after the keys exist. The agent holds
# the plain key and the encrypted key, and not the unauthorized key, so the agent tests can tell a loaded key from a
# refused one. The passphrase reaches ssh-add through SSH_ASKPASS, which reads PASSPHRASE_FILE, so the passphrase is
# never on a command line. Sourcing this file runs nothing.
# shellcheck shell=bash

readonly AGENT_SOCK="$FIXTURE_DIR/agent.sock"
readonly AGENT_ENV="$FIXTURE_DIR/agent.env"
readonly ASKPASS="$FIXTURE_DIR/askpass.sh"

# Stops the agent that this fixture started. It checks that the process was started with this fixture's socket path
# before it signals the PID, so an agent of another run, or an unrelated process, is left alone.
stop_agent() {
    if [[ -f "$AGENT_ENV" ]]; then
        local pid
        pid="$(sed -n 's/^SSH_AGENT_PID=\([0-9][0-9]*\).*/\1/p' "$AGENT_ENV")"
        if [[ -n "$pid" ]] && tr '\0' ' ' < "/proc/$pid/cmdline" 2>/dev/null | grep -q -F "$AGENT_SOCK"; then
            kill "$pid" 2>/dev/null || true
        fi
        rm -f "$AGENT_ENV"
    fi
    rm -f "$AGENT_SOCK"
}

# Starts a fresh agent and exports SSH_AUTH_SOCK and SSH_AGENT_PID, so the tests find it through SSH_AUTH_SOCK.
start_agent() {
    stop_agent
    ssh-agent -a "$AGENT_SOCK" -s > "$AGENT_ENV"
    source "$AGENT_ENV" > /dev/null
    export SSH_AUTH_SOCK SSH_AGENT_PID
    ssh-add -q "$CLIENT_KEY" < /dev/null
    cat > "$ASKPASS" <<ASKPASS_EOF
#!/bin/sh
cat "$PASSPHRASE_FILE"
echo
ASKPASS_EOF
    chmod 700 "$ASKPASS"
    SSH_ASKPASS="$ASKPASS" SSH_ASKPASS_REQUIRE=force DISPLAY=fixture ssh-add -q "$ENC_KEY" < /dev/null
}
