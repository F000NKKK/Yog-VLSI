#!/usr/bin/env bash
# Run after compiling current generated scripts with the component-tick
# runner (or the matching local Loader compiler). No JNI or Minecraft.
set -euo pipefail
cd "$(dirname "$0")/../.."
: "${JAVA_HOME:?Point to a local JDK 21}"
: "${SLF4J_JAR:?Point to SLF4J API jar}"
work=$(realpath "${1:?Existing generated JVM evidence directory}")
test -d "$work/classes"
test -s "$work/classes/vlsi/parity/ResidentSimulationServiceScript.class"
"$JAVA_HOME/bin/javac" -encoding UTF-8 -cp "$work/classes:$SLF4J_JAR" \
    -d "$work/classes" tools/script-parity/jvm/ResidentServiceProcess.java \
    tools/script-parity/jvm/ResidentConcurrencyParity.java
"$JAVA_HOME/bin/java" -cp "$work/classes:$SLF4J_JAR" vlsi.parity.ResidentConcurrencyParity \
    | tee "$work/resident-concurrency.log"
VLSI_RESIDENT_JAVA="$JAVA_HOME/bin/java" \
VLSI_RESIDENT_CLASSPATH="$work/classes:$SLF4J_JAR" \
cargo test --locked --manifest-path obj/Cargo.toml --lib \
    native::vm::tests::script_batch::resident::resident_service_lifecycle_and_fallback -- --ignored --exact --nocapture \
    | tee "$work/resident-service.log"
VLSI_RESIDENT_JAVA="$JAVA_HOME/bin/java" \
VLSI_RESIDENT_CLASSPATH="$work/classes:$SLF4J_JAR" \
cargo test --locked --manifest-path obj/Cargo.toml --lib \
    native::vm::tests::script_batch::resident::motion::motion_resident_lifecycle_and_fallback -- --ignored --exact --nocapture \
    | tee "$work/motion-resident-service.log"
VLSI_RESIDENT_JAVA="$JAVA_HOME/bin/java" \
VLSI_RESIDENT_CLASSPATH="$work/classes:$SLF4J_JAR" \
cargo test --locked --manifest-path obj/Cargo.toml --lib \
    native::vm::tests::script_batch::resident::inventory::inventory_resident_lifecycle_and_fallback -- --ignored --exact --nocapture \
    | tee "$work/inventory-resident-service.log"
VLSI_RESIDENT_JAVA="$JAVA_HOME/bin/java" \
VLSI_RESIDENT_CLASSPATH="$work/classes:$SLF4J_JAR" \
cargo test --locked --manifest-path obj/Cargo.toml --lib \
    native::board::chip_simulation::tests::installed_script_backend -- --ignored --exact --nocapture \
    | tee "$work/installed-resident-backend.log"
