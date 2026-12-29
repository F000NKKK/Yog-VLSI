#!/usr/bin/env bash
# Run after run-settle-batch-local.sh; compare the exact same bounded snapshots.
set -euo pipefail
cd "$(dirname "$0")/../.."
: "${JAVA_HOME:?Point to a local JDK 21}"
: "${SLF4J_JAR:?Point to SLF4J API jar}"
work=$(realpath "${1:?Existing settle-batch evidence directory}")
test -s "$work/native-settle-batches.bin"
test -d "$work/classes"
cargo test --locked --release --manifest-path obj/Cargo.toml --lib \
    native::vm::tests::tick_snapshots::benchmark_native_settle_batches -- --ignored --exact --nocapture \
    | tee "$work/native-settle-timing.log"
"$JAVA_HOME/bin/javac" -encoding UTF-8 -cp "$work/classes:$SLF4J_JAR" \
    -d "$work/classes" tools/script-parity/jvm/SettleBatchTransportBench.java
"$JAVA_HOME/bin/java" -Xms128m -Xmx512m -cp "$work/classes:$SLF4J_JAR" \
    vlsi.parity.SettleBatchTransportBench "$work/native-settle-batches.bin" \
    | tee "$work/jvm-settle-transport.csv"
