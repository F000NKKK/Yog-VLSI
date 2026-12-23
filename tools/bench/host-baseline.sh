#!/usr/bin/env bash
# Host-only baseline. No Minecraft/JVM launch, world writes, or mod publication.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
mkdir -p benchmark-evidence
evidence="$PWD/benchmark-evidence"
export CARGO_TARGET_DIR="$PWD/obj/target"
export CRITERION_HOME="$CARGO_TARGET_DIR/criterion"
export RUSTUP_TOOLCHAIN=1.100.0
{
  printf 'source: '; git rev-parse HEAD
  printf 'simulation source tree: '; git rev-parse HEAD:src
  printf 'benchmarks tree: '; git rev-parse HEAD:benches
  yog --version
  rustc --version --verbose
  cargo --version
  uname -a
  lscpu
} | tee "$evidence/environment.txt"

# The published CLI validates the Yog Script and generates obj/Cargo.toml.
yog check 2>&1 | tee "$evidence/check.log"
cargo test --manifest-path obj/Cargo.toml --locked --lib 2>&1 | tee "$evidence/test.log"
# Compile and smoke-test each Criterion benchmark before measuring.
yog bench --test 2>&1 | tee "$evidence/benchmark-prepare.log"
cp obj/Cargo.lock "$evidence/generated-Cargo.lock"
sha256sum yog.lock obj/Cargo.lock | tee "$evidence/locks.sha256"

# The executable is measured directly; Cargo compilation is not timed.
# Ask Cargo for the actual executable; it may live in build/.../out
# rather than release/deps with newer Cargo layouts.
(
  cd obj
  cargo bench --locked --bench vm --no-run --message-format=json
) > "$evidence/benchmark-artifacts.jsonl"
bench=$(jq -ers '
  [ .[] | select(.reason == "compiler-artifact" and .target.name == "vm"
      and (.target.kind | index("bench")) and .executable != null) | .executable ]
  | unique | if length == 1 then .[0] else error("Expected one VM benchmark executable") end
' "$evidence/benchmark-artifacts.jsonl")
test -x "$bench"
for group in vm_step vm_load; do
  # Each process contains all the existing group sizes; peak RSS is a
  # group-level high-water mark, not per-tick allocation or per-size RSS.
  /usr/bin/time -v -o "$evidence/$group.time.txt" "$bench" --bench "$group" 2>&1 | tee "$evidence/$group.log"
done
test -d "$CARGO_TARGET_DIR/criterion"
cp -a "$CARGO_TARGET_DIR/criterion" "$evidence/criterion"
git diff --exit-code -- src benches yog.toml yog.lock
