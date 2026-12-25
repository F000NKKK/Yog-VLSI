#!/usr/bin/env bash
# Run after the recursive parity script. JDK21 ThreadMXBean, local only.
set -euo pipefail
cd "$(dirname "$0")/../.."
: "${JAVA_HOME:?Point to a local JDK 21}"
: "${YOG_JAVA_API_JAR:?Point to the verified matching Yog Java API jar}"
work=$(realpath "${1:?Existing recursive parity evidence directory}")
test -s "$work/native.bin"
test -d "$work/classes"
"$JAVA_HOME/bin/javac" --release 21 -encoding UTF-8 -cp "$work/classes:$YOG_JAVA_API_JAR" \
    -d "$work/classes" tools/script-parity/jvm/NestedSettleAllocationBench.java
"$JAVA_HOME/bin/java" -Xms256m -Xmx512m -cp "$work/classes:$YOG_JAVA_API_JAR" \
    vlsi.parity.NestedSettleAllocationBench "$work/native.bin" | tee "$work/nested-settle-allocation.csv"
