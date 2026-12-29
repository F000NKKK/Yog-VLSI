#!/usr/bin/env bash
# Native movement planner vs compiled JVM, no gameplay or timing claim.
set -euo pipefail
cd "$(dirname "$0")/../.."
: "${JAVA_HOME:?Point to a local JDK 21}"
: "${YOG_JAVA_API_JAR:?Point to the verified matching Yog Java API jar}"
work=$(realpath -m "${1:?New evidence directory}")
mkdir "$work"
mkdir -p "$work/generated/vlsi/parity" "$work/classes"
yog check > "$work/yog-check.log" 2>&1
VLSI_PISTON_FIXTURES="$work/native.bin" cargo test --locked --manifest-path obj/Cargo.toml \
    --lib native::vm::tests::piston_snapshots::export_native_piston_plans -- --ignored --exact | tee "$work/native.log"
VLSI_PISTON_MOTION_FIXTURES="$work/native-motion.bin" cargo test --locked --manifest-path obj/Cargo.toml \
    --lib native::vm::tests::piston_motion_snapshots::export_native_piston_motion -- --ignored --exact | tee "$work/native-motion.log"
cargo run --locked --manifest-path tools/script-parity/Cargo.toml --example emit_pistons -- \
    "$work/generated/vlsi/parity"
"$JAVA_HOME/bin/javac" -encoding UTF-8 -cp "$YOG_JAVA_API_JAR" \
    -d "$work/classes" "$work/generated/vlsi/parity/"*.java tools/script-parity/jvm/{PistonParity,PistonMotionParity}.java
"$JAVA_HOME/bin/java" -cp "$work/classes:$YOG_JAVA_API_JAR" vlsi.parity.PistonParity "$work/native.bin" | tee "$work/jvm.log"
"$JAVA_HOME/bin/java" -cp "$work/classes:$YOG_JAVA_API_JAR" vlsi.parity.PistonMotionParity "$work/native-motion.bin" | tee "$work/motion-jvm.log"
