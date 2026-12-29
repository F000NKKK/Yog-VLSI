#!/usr/bin/env bash
# Real native VM to generated JVM graph snapshots; no Minecraft or CI timings.
set -euo pipefail
cd "$(dirname "$0")/../.."
: "${JAVA_HOME:?Point to a local JDK 21}"
: "${YOG_JAVA_API_SRC:?Point to the checked-out java-api/src/main/java}"
: "${SUBSTRATE_JAVA_SRC:?Point to Substrate-Data/ports/java/src/main/java}"
: "${SLF4J_JAR:?Point to slf4j-api-2.0.9.jar}"
work=$(realpath -m "${1:?New evidence directory}")
mkdir "$work"
mkdir -p "$work/generated/vlsi/parity" "$work/classes"
{
  git rev-parse HEAD
  rustc --version
  yog --version
  "$JAVA_HOME/bin/java" -version 2>&1
  printf 'CPU: '; grep -m1 '^model name' /proc/cpuinfo || true
  sha256sum src/simulation/wires/models/WireTopology.ys src/simulation/wires/systems/{WireScratch,WireWorkspace}.ys tools/script-parity/fixtures/WirePropagation.ys "$SLF4J_JAR"
} | tee "$work/environment.txt"
yog check > "$work/yog-check.log" 2>&1
VLSI_WIRE_FIXTURES="$work/native.bin" cargo test --locked --manifest-path obj/Cargo.toml \
    --lib native::vm::tests::wire_snapshots::export_native_wire_snapshots -- --ignored --exact \
    | tee "$work/native.log"
cargo run --locked --release --manifest-path tools/script-parity/Cargo.toml \
    --example emit_wire > "$work/generated/vlsi/parity/WirePropagationScript.java"
"$JAVA_HOME/bin/javac" -encoding UTF-8 -cp "$SLF4J_JAR" \
    -sourcepath "$YOG_JAVA_API_SRC:$SUBSTRATE_JAVA_SRC:$work/generated" \
    -d "$work/classes" "$work/generated/vlsi/parity/WirePropagationScript.java" \
    tools/script-parity/jvm/WireParity.java
"$JAVA_HOME/bin/java" -cp "$work/classes:$SLF4J_JAR" vlsi.parity.WireParity "$work/native.bin" \
    | tee "$work/jvm.log"
