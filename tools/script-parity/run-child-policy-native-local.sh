#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../.."
: "${YOG_SCRIPT_GENERATOR:?Path to source-built yog-script-generator}"
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
"$YOG_SCRIPT_GENERATOR" script src/Simulation/Nested/Models/NestedChildOutcome.ys \
    src/Simulation/Nested/Services/NestedChildStepPolicy.ys > "$work/child-policy-generated.rs"
cp tools/script-parity/native-child-policy-driver.rs "$work/probe.rs"
for mode in Debug Release; do
    flags=()
    if [ "$mode" = Release ]; then flags=(-O); fi
    "${RUSTC:-rustc}" --edition 2024 -D warnings "${flags[@]}" "$work/probe.rs" -o "$work/probe"
    "$work/probe"
done
