#!/usr/bin/env bash
# Real sparse native boards versus generated JVM topology; no CI timings.
set -euo pipefail
cd "$(dirname "$0")/../.."
: "${JAVA_HOME:?Point to a local JDK 21}"
: "${YOG_JAVA_API_SRC:?Point to checked-out java-api/src/main/java}"
: "${SUBSTRATE_JAVA_SRC:?Point to Substrate-Data/ports/java/src/main/java}"
: "${SLF4J_JAR:?Point to same SLF4J API jar}"
work=$(realpath "${1:?Existing evidence directory from run-wire-jvm-local.sh}")
test -s "$work/native.bin"
new="$work/topology"
mkdir "$new"
mkdir -p "$new/generated/vlsi/parity" "$new/classes"
VLSI_TOPOLOGY_FIXTURES="$new/native-topology.bin" cargo test --locked --manifest-path obj/Cargo.toml \
    --lib native::vm::tests::wire_snapshots::export_native_wire_topology -- --ignored --exact | tee "$new/native.log"
cargo run --locked --release --manifest-path tools/script-parity/Cargo.toml \
    --example emit_topology > "$new/generated/vlsi/parity/WireTopologyScript.java"
"$JAVA_HOME/bin/javac" -encoding UTF-8 -cp "$work/classes:$SLF4J_JAR" \
    -sourcepath "$YOG_JAVA_API_SRC:$SUBSTRATE_JAVA_SRC:$new/generated" \
    -d "$new/classes" "$new/generated/vlsi/parity/WireTopologyScript.java" \
    tools/script-parity/jvm/WireTopologyParity.java
"$JAVA_HOME/bin/java" -cp "$new/classes:$work/classes:$SLF4J_JAR" vlsi.parity.WireTopologyParity \
    "$new/native-topology.bin" "$work/native.bin" | tee "$new/jvm.log"
