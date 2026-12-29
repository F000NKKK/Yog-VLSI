#!/usr/bin/env bash
# Independent native snapshot oracle versus instance-owned JVM settle path.
# No Minecraft launch or CI. The JVM only imports state when initialized.
set -euo pipefail
cd "$(dirname "$0")/../.."
: "${JAVA_HOME:?Point to a local JDK 21}"
: "${YOG_JAVA_API_SRC:?Point to checked-out java-api/src/main/java}"
: "${SUBSTRATE_JAVA_SRC:?Point to Substrate-Data/ports/java/src/main/java}"
: "${SLF4J_JAR:?Point to SLF4J API jar}"
work=$(realpath -m "${1:?New evidence directory}")
bash tools/script-parity/run-component-tick-local.sh "$work"
VLSI_RESIDENT_FIXTURES="$work/native-resident-batches.bin" cargo test --locked --manifest-path obj/Cargo.toml \
    --lib native::vm::tests::tick_snapshots::resident::export_native_resident_batches -- --ignored --exact | tee "$work/resident-native.log"
"$JAVA_HOME/bin/javac" -encoding UTF-8 -cp "$work/classes:$SLF4J_JAR" \
    -d "$work/classes" tools/script-parity/jvm/ResidentSettleParity.java
"$JAVA_HOME/bin/java" -cp "$work/classes:$SLF4J_JAR" vlsi.parity.ResidentSettleParity \
    "$work/native-resident-batches.bin" | tee "$work/resident-jvm.log"
