#!/usr/bin/env bash
# Compile the actual authored nested-run selection in Debug and optimized Rust.
set -euo pipefail
cd "$(dirname "$0")/../.."
: "${YOG_SCRIPT_GENERATOR:?Path to source-built yog-script-generator}"
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
"$YOG_SCRIPT_GENERATOR" script src/simulation/nested/services/NestedRunSchedule.ys > "$work/nested-run-generated.rs"
cp tools/script-parity/native-nested-run-driver.rs "$work/probe.rs"
for mode in Debug Release; do
    flags=()
    if [ "$mode" = Release ]; then flags=(-O); fi
    "${RUSTC:-rustc}" --edition 2024 -D warnings "${flags[@]}" "$work/probe.rs" -o "$work/probe"
    "$work/probe"
done
