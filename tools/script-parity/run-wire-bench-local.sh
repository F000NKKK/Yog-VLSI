#!/usr/bin/env bash
# Time only after the real native snapshot/JVM parity run. Never invoke from CI.
set -euo pipefail
cd "$(dirname "$0")/../.."
: "${JAVA_HOME:?Point to the same JDK 21 as the parity run}"
: "${SLF4J_JAR:?Point to the same SLF4J jar as the parity run}"
work=$(realpath "${1:?Existing evidence directory from run-wire-jvm-local.sh}")
test -s "$work/native.bin"
test -s "$work/jvm.log"
"$JAVA_HOME/bin/javac" -encoding UTF-8 -cp "$work/classes:$SLF4J_JAR" \
    -d "$work/classes" tools/script-parity/jvm/WireBench.java
# Build optimized test before measuring; no build time included in CSV.
cargo test --locked --release --manifest-path obj/Cargo.toml --lib \
    native::vm::tests::wire_snapshots::benchmark_native_wire_passes -- --ignored --exact --nocapture \
    | tee "$work/rust-bench.log"
grep '^native-spatial,' "$work/rust-bench.log" > "$work/rust-wire.csv"
"$JAVA_HOME/bin/java" -Xms256m -Xmx512m -cp "$work/classes:$SLF4J_JAR" \
    vlsi.parity.WireBench "$work/native.bin" | tee "$work/jvm-wire.csv"
