#!/usr/bin/env bash
# Native recursive settle and generated JVM diagnostic tree; no game/CI timing.
set -euo pipefail
cd "$(dirname "$0")/../.."
: "${JAVA_HOME:?Point to a local JDK 21}"
: "${YOG_JAVA_API_JAR:?Point to the verified matching Yog Java API jar}"
work=$(realpath -m "${1:?New evidence directory}")
mkdir "$work"
mkdir -p "$work/generated/vlsi/parity" "$work/classes"
yog check > "$work/yog-check.log" 2>&1
VLSI_NESTED_RECURSIVE="$work/native.bin" cargo test --locked --manifest-path obj/Cargo.toml \
    --lib native::vm::tests::nested_recursive_snapshots::export_native_recursive_settle -- --ignored --exact | tee "$work/native.log"
cargo run --locked --manifest-path tools/script-parity/Cargo.toml --example emit_component_tick -- \
    "$work/generated/vlsi/parity"
"$JAVA_HOME/bin/javac" --release 17 -encoding UTF-8 -cp "$YOG_JAVA_API_JAR" \
    -d "$work/classes" "$work/generated/vlsi/parity/"*.java \
    tools/script-parity/jvm/NestedRecursiveParity.java tools/script-parity/jvm/ResidentServiceProcess.java \
    tools/script-parity/jvm/FixedSettleContract.java
"$JAVA_HOME/bin/java" -cp "$work/classes:$YOG_JAVA_API_JAR" vlsi.parity.NestedRecursiveParity "$work/native.bin" | tee "$work/jvm.log"
"$JAVA_HOME/bin/java" -cp "$work/classes:$YOG_JAVA_API_JAR" vlsi.parity.FixedSettleContract | tee "$work/scalar-contract.log"
VLSI_RESIDENT_JAVA="$JAVA_HOME/bin/java" VLSI_RESIDENT_CLASSPATH="$work/classes:$YOG_JAVA_API_JAR" \
    cargo test --locked --manifest-path obj/Cargo.toml --lib \
    native::vm::tests::nested_recursive_snapshots::resident::fixed_nested_leases_restore_and_isolate \
    -- --ignored --exact --nocapture 2>&1 | tee "$work/resident.log"
VLSI_RESIDENT_JAVA="$JAVA_HOME/bin/java" VLSI_RESIDENT_CLASSPATH="$work/classes:$YOG_JAVA_API_JAR" \
    cargo test --locked --manifest-path obj/Cargo.toml --lib \
    native::board::chip_simulation::tests::installed_nested_backend \
    -- --ignored --exact --nocapture 2>&1 | tee "$work/installed.log"
