#!/usr/bin/env bash
# Actual YUI generation + authored scripts on JDK 21, controlled native transport.
set -euo pipefail
cd "$(dirname "$0")/../.."
root=$PWD
: "${YOG_LOADER_SOURCE:?Loader checkout required}"
: "${YOG_SCRIPT_GENERATOR:?Source-built generator required}"
: "${YOG_JAVA_API_JAR:?Actual SDK Java API jar required}"
: "${JAVA_HOME:?JDK 21 required}"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
loader=$(realpath "$YOG_LOADER_SOURCE")
api=$(realpath "$YOG_JAVA_API_JAR")
"$YOG_SCRIPT_GENERATOR" resources
"$YOG_SCRIPT_GENERATOR" ui src/workbench/views/script/Workbench.yui
mkdir -p "$work/src" "$work/classes"
cat > "$work/Cargo.toml" <<TOML
[package]
name = "vlsi-workbench-codebehind-probe"
version = "0.0.0"
edition = "2024"
[dependencies]
yog-script-build = { path = "$loader/rust/crates/yog-script-build" }
TOML
cp "$loader/rust/Cargo.lock" "$work/Cargo.lock"
cp tools/script-parity/workbench-codebehind/build.rs.txt "$work/src/main.rs"
cargo run --offline --quiet --manifest-path "$work/Cargo.toml" -- "$root" "$api" "$JAVA_HOME/bin/javac" "$work"
"$JAVA_HOME/bin/javac" --release 17 -cp "$api:$work/workbench.jar" -d "$work/classes" tools/script-parity/workbench-codebehind/dev/yog/YogBus.java tools/script-parity/workbench-codebehind/Probe.java tools/script-parity/jvm/WorkbenchUnsignedParity.java
"$JAVA_HOME/bin/java" -cp "$work/classes:$api:$work/workbench.jar" Probe

"$JAVA_HOME/bin/java" -cp "$work/classes:$api:$work/workbench.jar" vlsi.parity.WorkbenchUnsignedParity
