#!/usr/bin/env bash
# Actual generated native model and service, pure host-side delta preparation.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
temp=$(mktemp -d)
trap 'rm -rf -- "$temp"' EXIT
export VLSI_BOARD_BUS_GENERATED="$temp/board-bus.g.rs"
"${YOG_SCRIPT_GENERATOR:-yog-script-generator}" script \
    src/Board/Models/BoardBusDriveState.ys \
    src/Board/Services/BoardBusDrives.ys > "$VLSI_BOARD_BUS_GENERATED"
rustc --edition 2024 -O tools/bench/board-bus-drives.rs -o "$temp/bench"
rustc --edition 2024 -O --cfg count_alloc tools/bench/board-bus-drives.rs -o "$temp/alloc"
if (( $# == 0 )); then "$temp/bench"; else for cpu in "$@"; do taskset -c "$cpu" "$temp/bench"; done; fi
"$temp/alloc"
