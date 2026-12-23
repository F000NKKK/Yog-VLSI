#!/usr/bin/env bash
# JVM-only paired allocation and timing samples, never run in CI.
set -euo pipefail
cd "$(dirname "$0")/../.."
: "${JAVA_HOME:?Point to the same JDK 21 as the parity run}"
: "${SLF4J_JAR:?Point to the same SLF4J jar as the parity run}"
work=$(realpath "${1:?Existing evidence directory from run-wire-jvm-local.sh}")
test -s "$work/native.bin"
grep -q '256 repeated-source checks passed' "$work/jvm.log"
"$JAVA_HOME/bin/javac" -encoding UTF-8 -cp "$work/classes:$SLF4J_JAR" \
    -d "$work/classes" tools/script-parity/jvm/WireResidentBench.java
"$JAVA_HOME/bin/java" -Xms256m -Xmx512m -cp "$work/classes:$SLF4J_JAR" \
    vlsi.parity.WireResidentBench "$work/native.bin" | tee "$work/jvm-resident.csv"
