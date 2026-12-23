#!/usr/bin/env bash
# Developer-only benchmark: no Minecraft, network, or CI execution.
set -euo pipefail
cd "$(dirname "$0")"
: "${JAVA_HOME:?Point to a local JDK 21}"
: "${YOG_JAVA_API_SRC:?Point to the checked-out java-api/src/main/java}"
: "${SUBSTRATE_JAVA_SRC:?Point to Substrate-Data/ports/java/src/main/java}"
: "${SLF4J_JAR:?Point to slf4j-api-2.0.9.jar}"
work=$(realpath -m "${1:-benchmark-evidence-jvm}")
mkdir -p "$work/generated/vlsi/parity" "$work/classes" "$work/frames"
{
  git rev-parse HEAD
  rustc --version
  "$JAVA_HOME/bin/java" -version 2>&1
  printf 'CPU: '; grep -m1 '^model name' /proc/cpuinfo || true
  sha256sum fixtures/GpuRaster2D.ys "$SLF4J_JAR"
} | tee "$work/environment.txt"
cargo test --locked --release > "$work/parity-rust.log" 2>&1
cargo run --locked --release --example emit_raster > "$work/generated/vlsi/parity/GpuRaster2DScript.java"
cargo run --locked --release --example compare_native -- fixtures "$work/frames"
"$JAVA_HOME/bin/javac" -encoding UTF-8 -cp "$SLF4J_JAR" \
    -sourcepath "$YOG_JAVA_API_SRC:$SUBSTRATE_JAVA_SRC:$work/generated" \
    -d "$work/classes" "$work/generated/vlsi/parity/GpuRaster2DScript.java" jvm/RasterBench.java
"$JAVA_HOME/bin/java" -cp "$work/classes:$SLF4J_JAR" vlsi.parity.RasterBench parity "$work/frames" | tee "$work/parity-jvm.log"
# Same 2 s warmup, 3 x 2 s samples; run sequentially, not alongside builds.
cargo run --locked --release --example compare_native -- bench "$work/frames" | tee "$work/rust-timings.csv"
"$JAVA_HOME/bin/java" -Xms256m -Xmx512m -cp "$work/classes:$SLF4J_JAR" vlsi.parity.RasterBench bench "$work/frames" | tee "$work/jvm-timings.csv"
