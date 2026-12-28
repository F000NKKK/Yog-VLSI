#!/usr/bin/env bash
set -euo pipefail
# Run after Yog compiler check has generated the actual native model.
ROOT=$(cd -- "$(dirname -- "$0")/../.." && pwd)
BASE=${1:-011f7faeef7bb56a240149e74e01c4864f7c20f6}
WORK=$(mktemp -d)
trap 'rm -rf -- "$WORK"' EXIT
cd "$ROOT"
git show "$BASE:src/vm/resident/inputs.rs" > "$WORK/old.rs"
cp src/Simulation/Native/resident/inputs.rs "$WORK/current.rs"
cp obj/script-generated/rust/src/Cables/Models/PortInputState.g.rs "$WORK/generated.rs"
cp tools/bench/port-input.rs "$WORK/main.rs"
cd "$WORK"
RUSTC=${RUSTC:-rustc}
"$RUSTC" --edition=2024 -O --crate-type=rlib --crate-name yog_script_native generated.rs -o libyog_script_native.rlib
"$RUSTC" --edition=2024 -O main.rs --extern yog_script_native=libyog_script_native.rlib -o bench
printf 'ports changed old_ns new_ns\n'
if [[ -n ${CPU:-} ]]; then
    taskset -c "$CPU" ./bench
else
    ./bench
fi
