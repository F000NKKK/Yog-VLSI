#!/usr/bin/env bash
# Real authored ALU camera and layout, compiled with the same source SDK as native tests.
set -euo pipefail
cd "$(dirname "$0")/../.."
: "${YOG_LOADER_SOURCE:?Loader checkout required}"
: "${YOG_JAVA_API_JAR:?Actual SDK Java API jar required}"
: "${YOG_SCRIPT_GENERATOR:?Source-built generator required}"
: "${JAVA_HOME:?JDK 21 required}"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
loader=$(realpath "$YOG_LOADER_SOURCE")
api=$(realpath "$YOG_JAVA_API_JAR")
"$YOG_SCRIPT_GENERATOR" resources
mkdir -p "$work/src" "$work/classes"
cat > "$work/Cargo.toml" <<TOML
[package]
name = "vlsi-alu-camera-probe"
version = "0.0.0"
edition = "2024"
[dependencies]
yog-script-build = { path = "$loader/rust/crates/yog-script-build" }
TOML
cp "$loader/rust/Cargo.lock" "$work/Cargo.lock"
cp tools/script-parity/alu-camera/build.rs.txt "$work/src/main.rs"
cargo run --offline --quiet --manifest-path "$work/Cargo.toml" -- "$PWD" "$api" "$JAVA_HOME/bin/javac" "$work"
"$JAVA_HOME/bin/javac" --release 17 -cp "$api:$work/camera.jar" -d "$work/classes" tools/script-parity/alu-camera/GraphCameraProbe.java tools/script-parity/alu-camera/GraphLayoutProbe.java
"$JAVA_HOME/bin/java" -cp "$work/classes:$api:$work/camera.jar" GraphCameraProbe
"$JAVA_HOME/bin/java" -cp "$work/classes:$api:$work/camera.jar" GraphLayoutProbe
