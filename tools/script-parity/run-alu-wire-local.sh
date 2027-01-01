#!/usr/bin/env bash
# Benchmark real generated graph wire geometry against the SDK Vec2.
set -euo pipefail
cd "$(dirname "$0")/../.."
: "${YOG_LOADER_SOURCE:?Loader checkout required}"
loader=$(realpath "$YOG_LOADER_SOURCE")
root=$PWD
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cat > "$work/Cargo.toml" <<TOML
[package]
name = "vlsi-alu-wire-probe"
version = "0.0.0"
edition = "2024"
[[bin]]
name = "vlsi-alu-wire-probe"
path = "$root/tools/script-parity/alu-flow/GraphWireCurveBench.rs"
[dependencies]
yog-api = { path = "$loader/rust/crates/yog-api" }
TOML
cp "$loader/rust/Cargo.lock" "$work/Cargo.lock"
cargo run --offline --profile "${YOG_BENCH_PROFILE:-release}" --quiet --manifest-path "$work/Cargo.toml"
