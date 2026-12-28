#!/usr/bin/env bash
# Actual generated model + actual board adapter, pure host-side delta preparation.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
export VLSI_BOARD_BUS_GENERATED="$PWD/obj/script-generated/rust/src/Board/Models/BoardBusDriveState.g.rs"
export VLSI_BOARD_BUS_ADAPTER="$PWD/src/Board/Native/bus_drives.rs"
test -f "$VLSI_BOARD_BUS_GENERATED"
temp=$(mktemp -d)
trap 'rm -rf -- "$temp"' EXIT
rustc --edition 2024 -O tools/bench/board-bus-drives.rs -o "$temp/bench"
rustc --edition 2024 -O --cfg count_alloc tools/bench/board-bus-drives.rs -o "$temp/alloc"
for cpu in "$@"; do taskset -c "$cpu" "$temp/bench"; done
"$temp/alloc"
