#!/usr/bin/env bash
# Real native electrical phases and generated JVM composition; no release or CI.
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
  sha256sum src/Simulation/{CellElectrical,WireTopology,WirePropagation,WireScratch,WireWorkspace}.ys
} | tee "$work/environment.txt"
yog check > "$work/yog-check.log" 2>&1
VLSI_ELECTRICAL_FIXTURES="$work/native-cells.bin" VLSI_PHASE_FIXTURES="$work/native-phases.bin" \
    cargo test --locked --manifest-path obj/Cargo.toml --lib vm::tests::electrical_snapshots::export_native_electrical_ \
    -- --ignored | tee "$work/native.log"
for pair in 'emit_electrical CellElectrical' 'emit_topology WireTopology' 'emit_wire WirePropagation'; do
    read -r example script <<< "$pair"
    cargo run --locked --release --manifest-path tools/script-parity/Cargo.toml --example "$example" \
        > "$work/generated/vlsi/parity/${script}Script.java"
done
"$JAVA_HOME/bin/javac" -encoding UTF-8 -cp "$SLF4J_JAR" \
    -sourcepath "$YOG_JAVA_API_SRC:$SUBSTRATE_JAVA_SRC:$work/generated" \
    -d "$work/classes" "$work/generated/vlsi/parity/"*.java tools/script-parity/jvm/ElectricalParity.java
"$JAVA_HOME/bin/java" -cp "$work/classes:$SLF4J_JAR" vlsi.parity.ElectricalParity \
    "$work/native-cells.bin" "$work/native-phases.bin" | tee "$work/jvm.log"
