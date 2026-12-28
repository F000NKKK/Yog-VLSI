#!/usr/bin/env bash
set -euo pipefail
# Compare the actual authored service with the immediately preceding Rust
# transport and its actual generated model. The generator is the source of truth.
ROOT=$(cd -- "$(dirname -- "$0")/../.." && pwd)
BASE=${1:-aaeb67f48bee131a95a86ad98c7d34b73106fd10}
WORK=$(mktemp -d)
trap 'rm -rf -- "$WORK"' EXIT
cd "$ROOT"
GENERATOR=${YOG_SCRIPT_GENERATOR:-yog-script-generator}
git show "$BASE:src/Simulation/Native/resident/inputs.rs" > "$WORK/old.rs"
cp tools/bench/port-input.rs "$WORK/main.rs"
cp src/Cables/Models/PortInputState.ys src/Cables/Services/PendingInputs.ys "$WORK/"
# The baseline model has the same class name. Keep its file separate and
# run standalone generation outside the IDE's project lock.
mkdir "$WORK/baseline"
git show "$BASE:src/Cables/Models/PortInputState.ys" > "$WORK/baseline/PortInputState.ys"
cd "$WORK"
"$GENERATOR" script baseline/PortInputState.ys > old-generated.rs
"$GENERATOR" script PortInputState.ys PendingInputs.ys > generated.rs
RUSTC=${RUSTC:-rustc}
"$RUSTC" --edition=2024 -O --crate-type=rlib --crate-name yog_script_native old-generated.rs -o libyog_script_native.rlib
"$RUSTC" --edition=2024 -O --crate-type=rlib --crate-name yog_script_current generated.rs -o libyog_script_current.rlib
"$RUSTC" --edition=2024 -O main.rs --extern yog_script_native=libyog_script_native.rlib --extern yog_script_current=libyog_script_current.rlib -o bench
printf 'ports changed pattern old_ns new_ns\n'
if [[ -n ${CPU:-} ]]; then
    taskset -c "$CPU" ./bench
else
    ./bench
fi
