#!/usr/bin/env bash
# Run only against an explicitly designated disposable, loopback-only server.
set -euo pipefail

die() { printf '%s\n' "$*" >&2; exit 1; }

[[ $# -ge 2 ]] || die "Usage: $0 TEST_SERVER_DIR VLSI_PACKAGE [-- SERVER_COMMAND ...]"
server=$(realpath -e -- "$1")
package=$(realpath -e -- "$2")
shift 2
[[ -d "$server" && -f "$server/.vlsi-resident-test-root" ]] ||
    die "Refusing an unmarked server directory (see README)."
[[ -f "$package" && "${package##*/}" == yog-vlsi.yog ]] ||
    die "Expected a package named yog-vlsi.yog (CLI derives mod id from the filename)."
[[ -d "$server/mods" && -d "$server/yog-mods" ]] || die "Install prepared test mods first."
cmp -s "$package" "$server/yog-mods/yog-vlsi.yog" ||
    die "The reload package must match the installed VLSI package byte-for-byte."
[[ -f "$server/eula.txt" ]] && grep -qx 'eula=true' "$server/eula.txt" ||
    die "Minecraft EULA acceptance must be handled before this test."
[[ -f "$server/server.properties" ]] || die "Missing isolated server.properties."

# Reject duplicate keys as Java Properties would choose the last one.
read_property() {
    local key=$1
    awk -v k="$key" '
        /^[[:space:]]*[#!]/ { next }
        $0 ~ ("^[[:space:]]*" k "[[:space:]]*[:=]") {
            count++; sub("^[[:space:]]*" k "[[:space:]]*[:=][[:space:]]*", "");
            sub(/\r$/, ""); print
        }
        END { if (count != 1) exit 1 }
    ' "$server/server.properties"
}
require_property() {
    local key=$1 expected=$2 actual
    actual=$(read_property "$key") || die "Property $key must occur exactly once."
    [[ "$actual" == "$expected" ]] || die "Required property: $key=$expected"
}
require_property server-ip 127.0.0.1
require_property level-name vlsi-fixture-world
require_property enable-rcon false
require_property enable-query false
require_property online-mode false

# Properties allows escape sequences and alternate separators. For this
# deliberately narrow fixture accept only straightforward key=value lines.
awk '
    { sub(/\r$/, "") }
    /^[[:space:]]*$/ || /^[[:space:]]*[#!]/ { next }
    /^[[:alnum:]_.-]+=[^\\]*$/ { next }
    { exit 1 }
' "$server/server.properties" || die "Use plain, unescaped key=value server.properties."
[[ ! -L "$server/vlsi-fixture-world" ]] || die "Refusing a symlinked test world."

# The public Loader intentionally excludes the development control channel.
# Start-only mode verifies its real JNI path without attempting a reload.
mode=${VLSI_PROBE_MODE:-reload}
[[ "$mode" == reload || "$mode" == startup ]] || die "Set VLSI_PROBE_MODE to startup or reload."
# Development Loader uses authenticated TCP on loopback, not AF_UNIX.
valid_port() {
    [[ "$1" =~ ^[1-9][0-9]{0,4}$ ]] && (( $1 >= 1024 && $1 <= 65535 ))
}
game_port=$(read_property server-port) || die "Property server-port must occur exactly once."
control_port=${VLSI_PROBE_CONTROL_PORT:-}
valid_port "$game_port" || die "Use an unprivileged test server-port."
if [[ "$mode" == reload ]]; then
    valid_port "$control_port" || die "Set VLSI_PROBE_CONTROL_PORT to a distinct unused port (1024-65535)."
    [[ "$control_port" != "$game_port" ]] || die "The game and control ports must differ."
fi

if (( $# )); then
    [[ "$1" == -- ]] || die "Separate a custom server command with --."
    shift
    (( $# )) || die "Missing custom server command."
    command=("$@")
else
    command=(java -Xms512m -Xmx2g -jar fabric-server-launch.jar nogui)
fi
timeout_seconds=${VLSI_PROBE_TIMEOUT_SECONDS:-180}
[[ "$timeout_seconds" =~ ^[1-9][0-9]{0,3}$ ]] && (( timeout_seconds <= 3600 )) ||
    die "Timeout must be an integer from 1 to 3600 seconds."
if [[ "$mode" == reload ]]; then
    command -v yog >/dev/null || die "Yog CLI is required."
    command -v openssl >/dev/null || die "openssl is required for a fresh control token."
    command -v timeout >/dev/null || die "GNU timeout is required."
fi

runtime=$(mktemp -d /tmp/vlsi-resident.XXXXXXXX)
log=
pid=
passed=false
cleanup() {
    local status=$?
    trap - EXIT INT TERM
    if [[ -n "$pid" ]] && kill -0 "$pid" 2>/dev/null; then
        printf 'stop\n' >&3 || true
        for ((i=0; i<20; i++)); do
            kill -0 "$pid" 2>/dev/null || break
            sleep 1
        done
        if kill -0 "$pid" 2>/dev/null; then
            status=1
            kill -TERM "$pid" 2>/dev/null || true
            for ((i=0; i<5; i++)); do
                kill -0 "$pid" 2>/dev/null || break
                sleep 1
            done
        fi
        if kill -0 "$pid" 2>/dev/null; then
            kill -KILL "$pid" 2>/dev/null || true
        fi
    fi
    if [[ -n "$pid" ]] && ! wait "$pid"; then status=1; fi
    exec 3>&-
    rm -rf -- "$runtime"
    if [[ -n "$log" ]]; then
        printf 'Server log: %s\n' "$log"
        if grep -Eq 'VLSI-RESIDENT (START|RELOAD) FAIL' "$log"; then status=1; fi
    fi
    if [[ "$passed" == true && "$status" == 0 ]]; then
        if [[ "$mode" == startup ]]; then
            printf 'VLSI-RESIDENT JNI startup PASS (see server log)\n'
        else
            printf 'VLSI-RESIDENT lifecycle PASS (see server log)\n'
        fi
    fi
    exit "$status"
}
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM
log=$(mktemp "$server/resident-probe.XXXXXXXX.log")
mkfifo "$runtime/console"
exec 3<>"$runtime/console"
if [[ "$mode" == reload ]]; then
    export VLSI_RESIDENT_RELOAD_MARKER="$runtime/reloaded"
    export YOG_CONTROL_SOCKET="127.0.0.1:$control_port"
    export YOG_CONTROL_TOKEN="$(openssl rand -hex 32)"
else
    unset VLSI_RESIDENT_RELOAD_MARKER YOG_CONTROL_SOCKET YOG_CONTROL_TOKEN
fi
(
    cd -- "$server"
    exec "${command[@]}"
) <&3 >"$log" 2>&1 &
pid=$!

wait_marker() {
    local expected=$1 deadline=$((SECONDS + timeout_seconds))
    while (( SECONDS < deadline )); do
        if grep -Eq 'VLSI-RESIDENT (START|RELOAD) FAIL' "$log"; then
            die "Probe reported FAIL."
        fi
        if grep -Fq "$expected" "$log"; then return; fi
        kill -0 "$pid" 2>/dev/null || die "Server exited before $expected."
        sleep 1
    done
    die "Timed out waiting for $expected."
}

wait_marker 'VLSI-RESIDENT START PASS: actual JNI open/advance/snapshot/close'
kill -0 "$pid" 2>/dev/null || die "Server exited after startup."
if [[ "$mode" == startup ]]; then
    passed=true
    exit 0
fi
# Dev Loader binds its control listener during native initialization, before
# the server Started event. The CLI authenticates and checks the reload
# acknowledgement. Never retry a potentially completed swap on timeout.
timeout "$timeout_seconds" yog control hot-reload "$package" ||
    die "Hot reload control command failed."
touch "$VLSI_RESIDENT_RELOAD_MARKER"
wait_marker 'VLSI-RESIDENT RELOAD PASS: old epoch rejected, fresh lease works'
kill -0 "$pid" 2>/dev/null || die "Server exited after reload."
passed=true
