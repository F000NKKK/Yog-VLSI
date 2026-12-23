#!/usr/bin/env bash
# Independent JVM state evolution compared with real native ticks; no timings.
set -euo pipefail
cd "$(dirname "$0")/../.."
: "${JAVA_HOME:?Point to a local JDK 21}"
: "${YOG_JAVA_API_SRC:?Point to checked-out java-api/src/main/java}"
: "${SUBSTRATE_JAVA_SRC:?Point to Substrate-Data/ports/java/src/main/java}"
: "${SLF4J_JAR:?Point to SLF4J API jar}"
work=$(realpath -m "${1:?New evidence directory}")
mkdir "$work"
mkdir -p "$work/generated/vlsi/parity" "$work/classes"
{
  git rev-parse HEAD
  rustc --version
  yog --version
  "$JAVA_HOME/bin/java" -version 2>&1
  sha256sum tools/script-parity/fixtures/{CellElectrical,ComponentTick,WireTopology,WirePropagation}.ys
} | tee "$work/environment.txt"
yog check > "$work/yog-check.log" 2>&1
VLSI_TICK_FIXTURES="$work/native-ticks.bin" cargo test --locked --manifest-path obj/Cargo.toml \
    --lib vm::tests::tick_snapshots::export_native_ticks -- --ignored --exact | tee "$work/native.log"
for pair in 'emit_component_tick ComponentTick' 'emit_topology WireTopology' 'emit_wire WirePropagation'; do
    read -r example script <<< "$pair"
    cargo run --locked --release --manifest-path tools/script-parity/Cargo.toml --example "$example" \
        > "$work/generated/vlsi/parity/${script}Script.java"
done
"$JAVA_HOME/bin/javac" -encoding UTF-8 -cp "$SLF4J_JAR" \
    -sourcepath "$YOG_JAVA_API_SRC:$SUBSTRATE_JAVA_SRC:$work/generated" \
    -d "$work/classes" "$work/generated/vlsi/parity/"*.java tools/script-parity/jvm/ComponentTickParity.java
"$JAVA_HOME/bin/java" -cp "$work/classes:$SLF4J_JAR" vlsi.parity.ComponentTickParity \
    "$work/native-ticks.bin" | tee "$work/jvm.log"
