#!/usr/bin/env bash
# Compile the authored stabilization policy and count its actual allocations.
set -euo pipefail
cd "$(dirname "$0")/../.."
: "${YOG_SCRIPT_GENERATOR:?Path to the matching source-built yog-script-generator}"
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
"$YOG_SCRIPT_GENERATOR" script src/Compilation/Models/CircuitFingerprint.ys \
    src/Simulation/Services/SimulationSettleLoop.ys > "$work/settle-loop-generated.rs"
cp tools/script-parity/native-settle-loop-driver.rs "$work/probe.rs"
for mode in Debug Release; do
    flags=()
    if [ "$mode" = Release ]; then flags=(-O); fi
    "${RUSTC:-rustc}" --edition 2024 -D warnings "${flags[@]}" "$work/probe.rs" -o "$work/probe"
    "$work/probe"
done
