#!/usr/bin/env bash
# Use the actual emitted model and the real Rust projection adapter.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
export VLSI_FACE_ROLES_GENERATED="$PWD/obj/script-generated/rust/src/Board/Models/BoardFaceRoles.g.rs"
export VLSI_FACE_ROLES_ADAPTER="$PWD/src/Board/Native/face_roles.rs"
test -f "$VLSI_FACE_ROLES_GENERATED"
temp=$(mktemp -d)
trap 'rm -rf -- "$temp"' EXIT
rustc --edition 2024 -O tools/bench/board-face-roles.rs -o "$temp/bench"
if (( $# == 0 )); then "$temp/bench"; else for cpu in "$@"; do taskset -c "$cpu" "$temp/bench"; done; fi
