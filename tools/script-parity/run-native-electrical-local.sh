#!/usr/bin/env bash
# Real native VM oracle vs the compiled Yog Script electrical/wire phases.
# No Minecraft, CI timing assertions, or published artifacts.
set -euo pipefail
generator=$(realpath "${1:?Path to source-built yog-script-generator}")
compiler=$(realpath "${2:?Path to source-built yog-script-compiler}")
work=$(realpath -m "${3:?New evidence directory}")
mkdir "$work"
cd "$(dirname "$0")/../.."
{
    git rev-parse HEAD
    rustc --version
    "$generator" --version
    "$compiler" --version
} | tee "$work/environment.txt"
"$compiler" check >"$work/check.log" 2>&1
VLSI_ELECTRICAL_FIXTURES="$work/cells.bin" VLSI_PHASE_FIXTURES="$work/phases.bin" \
    cargo test --locked --manifest-path obj/Cargo.toml --lib native::vm::tests::electrical_snapshots::export_native_electrical_ \
    -- --ignored | tee "$work/electrical-reference.log"
VLSI_TOPOLOGY_FIXTURES="$work/topology.bin" VLSI_WIRE_FIXTURES="$work/wires.bin" \
    cargo test --locked --manifest-path obj/Cargo.toml --lib native::vm::tests::wire_snapshots::export_native_wire_ \
    -- --ignored | tee "$work/wire-reference.log"
"$generator" script src/simulation/cells/models/{FaceDirection,BlockCode}.ys \
    src/simulation/cells/models/BoardGeometry.ys src/simulation/wires/models/{WireTopology,WireShape,WireSignal}.ys \
    src/simulation/components/systems/{CellElectrical,PowerBeforeWire,PowerReception}.ys src/simulation/wires/systems/WireScratch.ys \
    >"$work/electrical.g.rs"
# A separate crate exercises the generated public surface; inspect optimized
# assembly (host architecture) without changing source or target features.
rustc --edition=2024 -D warnings -O --crate-type=rlib --crate-name electrical \
    --emit="link=$work/libelectrical.rlib,asm=$work/electrical.s" "$work/electrical.g.rs"
rustc --edition=2024 -D warnings -O tools/script-parity/native-electrical-driver.rs \
    --extern electrical="$work/libelectrical.rlib" -o "$work/driver"
"$work/driver" "$work/cells.bin" "$work/phases.bin" "$work/topology.bin" "$work/wires.bin" | tee "$work/parity.log"
