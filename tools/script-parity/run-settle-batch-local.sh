#!/usr/bin/env bash
# Real native settle request versus actual compiled Yog Script batch service.
set -euo pipefail
cd "$(dirname "$0")/../.."
: "${JAVA_HOME:?Point to a local JDK 21}"
: "${YOG_JAVA_API_SRC:?Point to checked-out java-api/src/main/java}"
: "${SUBSTRATE_JAVA_SRC:?Point to Substrate-Data/ports/java/src/main/java}"
: "${SLF4J_JAR:?Point to SLF4J API jar}"
work=$(realpath -m "${1:?New evidence directory}")
bash tools/script-parity/run-component-tick-local.sh "$work"
VLSI_BATCH_FIXTURES="$work/native-settle-batches.bin" cargo test --locked --manifest-path obj/Cargo.toml \
    --lib native::vm::tests::tick_snapshots::export_native_settle_batches -- --ignored --exact | tee "$work/batch-native.log"
"$JAVA_HOME/bin/javac" -encoding UTF-8 -cp "$work/classes:$SLF4J_JAR" \
    -d "$work/classes" tools/script-parity/jvm/SettleBatchParity.java
"$JAVA_HOME/bin/java" -cp "$work/classes:$SLF4J_JAR" vlsi.parity.SettleBatchParity \
    "$work/native-settle-batches.bin" | tee "$work/batch-jvm.log"
export VLSI_BATCH_REQUEST="$work/batch-request.ydata"
export VLSI_BATCH_REPLY="$work/batch-reply.ydata"
cargo test --locked --manifest-path obj/Cargo.toml --lib \
    native::vm::tests::script_batch::export_native_batch_request -- --ignored --exact
"$JAVA_HOME/bin/javac" -encoding UTF-8 -cp "$work/classes:$SLF4J_JAR" \
    -d "$work/classes" tools/script-parity/jvm/SettleBatchFrame.java
"$JAVA_HOME/bin/java" -cp "$work/classes:$SLF4J_JAR" vlsi.parity.SettleBatchFrame \
    "$VLSI_BATCH_REQUEST" "$VLSI_BATCH_REPLY" | tee "$work/frame-jvm.log"
cargo test --locked --manifest-path obj/Cargo.toml --lib \
    native::vm::tests::script_batch::read_generated_batch_reply -- --ignored --exact
