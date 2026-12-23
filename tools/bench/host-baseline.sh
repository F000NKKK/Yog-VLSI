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
  if ! lscpu; then
    printf "available logical CPUs: "; nproc
    # Container runtimes may omit the CPU topology in sysfs.
    grep -m1 -E "^(model name|Hardware)[[:space:]]*:" /proc/cpuinfo || true
  fi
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
  python3 - "$evidence/$group.time.txt" "$bench" "$group" <<'TIMING' 2>&1 | tee "$evidence/$group.log"
import resource
import subprocess
import sys
import time
from pathlib import Path

report, executable, group = sys.argv[1:]
start = time.monotonic()
result = subprocess.run([executable, "--bench", group], check=False)
usage = resource.getrusage(resource.RUSAGE_CHILDREN)
# Linux reports ru_maxrss in KiB; macOS reports bytes.
peak_kib = usage.ru_maxrss / 1024 if sys.platform == "darwin" else usage.ru_maxrss
Path(report).write_text(
    f"Elapsed seconds: {time.monotonic() - start:.6f}\n"
    f"User CPU seconds: {usage.ru_utime:.6f}\n"
    f"System CPU seconds: {usage.ru_stime:.6f}\n"
    f"Maximum resident set size (kbytes): {peak_kib:.0f}\n"
    f"Exit status: {result.returncode}\n"
)
raise SystemExit(result.returncode)
TIMING
done
test -d "$CARGO_TARGET_DIR/criterion"
cp -a "$CARGO_TARGET_DIR/criterion" "$evidence/criterion"
git diff --exit-code -- src benches yog.toml yog.lock
