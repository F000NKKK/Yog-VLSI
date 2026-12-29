#!/usr/bin/env bash
# Run after the un-timed resident parity script. No CI or Minecraft launch.
set -euo pipefail
cd "$(dirname "$0")/../.."
: "${JAVA_HOME:?Point to a local JDK 21}"
: "${SLF4J_JAR:?Point to SLF4J API jar}"
work=$(realpath "${1:?Existing resident settle evidence directory}")
test -s "$work/native-resident-batches.bin"
test -d "$work/classes"
cargo test --locked --release --manifest-path obj/Cargo.toml --lib \
    native::vm::tests::tick_snapshots::resident::bench::benchmark_native_resident_requests -- --ignored --exact --nocapture \
    | tee "$work/native-resident-timing.log"
"$JAVA_HOME/bin/javac" -encoding UTF-8 -cp "$work/classes:$SLF4J_JAR" \
    -d "$work/classes" tools/script-parity/jvm/ResidentSettleBench.java
"$JAVA_HOME/bin/java" -Xms128m -Xmx512m -cp "$work/classes:$SLF4J_JAR" \
    vlsi.parity.ResidentSettleBench "$work/native-resident-batches.bin" \
    | tee "$work/jvm-resident-timing.csv"
