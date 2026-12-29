#!/usr/bin/env bash
# Native inventory mover phase and full tick versus compiled JVM; no gameplay or timing claim.
set -euo pipefail
cd "$(dirname "$0")/../.."
: "${JAVA_HOME:?Point to a local JDK 21}"
: "${YOG_JAVA_API_JAR:?Point to the verified matching Yog Java API jar}"
work=$(realpath -m "${1:?New evidence directory}")
mkdir "$work"
mkdir -p "$work/generated/vlsi/parity" "$work/classes"
yog check > "$work/yog-check.log" 2>&1
VLSI_INVENTORY_FIXTURES="$work/native.bin" cargo test --locked --manifest-path obj/Cargo.toml \
    --lib native::vm::tests::inventory_snapshots::export_native_inventory -- --ignored --exact | tee "$work/native.log"
VLSI_INVENTORY_TICKS="$work/ticks.bin" cargo test --locked --manifest-path obj/Cargo.toml \
    --lib native::vm::tests::inventory_snapshots::export_native_inventory_ticks -- --ignored --exact | tee "$work/native-ticks.log"
VLSI_INVENTORY_BATCHES="$work/batches.bin" cargo test --locked --manifest-path obj/Cargo.toml \
    --lib native::vm::tests::inventory_batch_snapshots::export_native_inventory_batches -- --ignored --exact | tee "$work/native-batches.log"
cargo run --locked --manifest-path tools/script-parity/Cargo.toml --example emit_component_tick -- \
    "$work/generated/vlsi/parity"
"$JAVA_HOME/bin/javac" -encoding UTF-8 -cp "$YOG_JAVA_API_JAR" \
    -d "$work/classes" "$work/generated/vlsi/parity/"*.java tools/script-parity/jvm/{InventoryParity,InventoryTickParity,InventoryBatchParity,InventoryImportContract}.java
"$JAVA_HOME/bin/java" -cp "$work/classes:$YOG_JAVA_API_JAR" vlsi.parity.InventoryImportContract | tee "$work/import-contract.log"
"$JAVA_HOME/bin/java" -cp "$work/classes:$YOG_JAVA_API_JAR" vlsi.parity.InventoryParity "$work/native.bin" | tee "$work/jvm.log"
"$JAVA_HOME/bin/java" -cp "$work/classes:$YOG_JAVA_API_JAR" vlsi.parity.InventoryTickParity "$work/ticks.bin" | tee "$work/tick-jvm.log"
"$JAVA_HOME/bin/java" -cp "$work/classes:$YOG_JAVA_API_JAR" vlsi.parity.InventoryBatchParity "$work/batches.bin" | tee "$work/batch-jvm.log"
