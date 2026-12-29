#!/usr/bin/env bash
# Full native tick with changing sparse geometry vs independently compiled JVM.
set -euo pipefail
cd "$(dirname "$0")/../.."
: "${JAVA_HOME:?Point to a local JDK 21}"
: "${YOG_JAVA_API_JAR:?Point to verified matching Yog Java API jar}"
work=$(realpath -m "${1:?New evidence directory}")
mkdir "$work"
mkdir -p "$work/generated/vlsi/parity" "$work/classes"
yog check > "$work/yog-check.log" 2>&1
VLSI_PISTON_TICK_FIXTURES="$work/native.bin" cargo test --locked --manifest-path obj/Cargo.toml \
    --lib native::vm::tests::piston_tick_snapshots::export_native_piston_ticks -- --ignored --exact | tee "$work/native.log"
cargo run --locked --manifest-path tools/script-parity/Cargo.toml --example emit_component_tick -- "$work/generated/vlsi/parity"
# The mutation may borrow the board at command entry, but must not allocate
# a reference adapter for each changed cell inside ApplyMoves.
if sed -n '/private void ApplyMoves(/,/private boolean Sticky(/p' "$work/generated/vlsi/parity/PistonMotionSystemScript.java" | grep -q 'new dev.yog.script.Ref'; then
    echo "Unexpected per-cell reference adapter in piston motion" >&2
    exit 1
fi
"$JAVA_HOME/bin/javac" -encoding UTF-8 -cp "$YOG_JAVA_API_JAR" \
    -d "$work/classes" "$work/generated/vlsi/parity/"*.java tools/script-parity/jvm/PistonTickParity.java
"$JAVA_HOME/bin/java" -cp "$work/classes:$YOG_JAVA_API_JAR" vlsi.parity.PistonTickParity "$work/native.bin" | tee "$work/jvm.log"
