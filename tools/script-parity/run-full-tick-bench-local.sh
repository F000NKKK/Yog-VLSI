#!/usr/bin/env bash
# Local full tick parity and timing; not invoked by CI.
set -euo pipefail
cd "$(dirname "$0")/../.."
: "${JAVA_HOME:?Point to matching JDK 21}"
: "${SLF4J_JAR:?Point to same SLF4J jar as the tick parity run}"
work=$(realpath "${1:?Existing evidence directory from run-component-tick-local.sh}")
b="$work/full-bench"
mkdir "$b"
VLSI_TICK_BENCH_FIXTURES="$b/native-benchmark-ticks.bin" cargo test --locked --manifest-path obj/Cargo.toml \
    --lib native::vm::tests::tick_snapshots::export_native_tick_benchmark -- --ignored --exact
"$JAVA_HOME/bin/javac" -encoding UTF-8 -cp "$work/classes:$SLF4J_JAR" -d "$work/classes" \
    tools/script-parity/jvm/ComponentTickParity.java tools/script-parity/jvm/ComponentTickBench.java
"$JAVA_HOME/bin/java" -Xms256m -Xmx512m -cp "$work/classes:$SLF4J_JAR" vlsi.parity.ComponentTickParity \
    "$b/native-benchmark-ticks.bin" | tee "$b/parity.log"
cargo test --locked --release --manifest-path obj/Cargo.toml --lib \
    native::vm::tests::tick_snapshots::benchmark_native_static_ticks -- --ignored --exact --nocapture | tee "$b/native.log"
grep '^native-tick,' "$b/native.log" > "$b/native.csv"
"$JAVA_HOME/bin/java" -Xms256m -Xmx512m -cp "$work/classes:$SLF4J_JAR" vlsi.parity.ComponentTickBench \
    "$b/native-benchmark-ticks.bin" | tee "$b/jvm.csv"
