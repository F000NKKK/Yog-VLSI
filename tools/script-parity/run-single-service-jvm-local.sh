#!/usr/bin/env bash
# Compile the production Yog Script service to Java with the matching source SDK.
set -euo pipefail
cd "$(dirname "$0")/../.."
relative="${1:?Authored service path}"
driver="${2:?JVM driver class}"
: "${YOG_LOADER_SOURCE:?Path to the matching Loader checkout}"
: "${JAVA_HOME:?Path to JDK 21}"
: "${YOG_JAVA_API_JAR:?Path to the matching Yog Java API jar}"
root=$(pwd -P)
loader=$(cd "$YOG_LOADER_SOURCE" && pwd -P)
api=$(realpath "$YOG_JAVA_API_JAR")
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
mkdir -p "$work/src" "$work/generated" "$work/classes"
cp tools/script-parity/examples/emit_single_service.rs "$work/src/main.rs"
cat > "$work/Cargo.toml" <<TOML
[package]
name = "single-service-parity"
version = "0.1.0"
edition = "2024"
publish = false
[dependencies]
yog-script-analyze = { path = "$loader/rust/crates/yog-script-analyze" }
yog-script-java = { path = "$loader/rust/crates/yog-script-java" }
TOML
cargo run --offline --quiet --manifest-path "$work/Cargo.toml" -- "$root" "$work/generated" "$relative"
"$JAVA_HOME/bin/javac" --release 21 -encoding UTF-8 -cp "$api" -d "$work/classes" \
    "$work/generated/"*.java "tools/script-parity/jvm/$driver.java"
"$JAVA_HOME/bin/java" -cp "$work/classes:$api" "vlsi.parity.$driver"
