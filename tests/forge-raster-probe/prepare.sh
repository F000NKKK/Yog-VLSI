#!/usr/bin/env bash
# Generate the test-only mod's exact script fixture and command batches.
set -euo pipefail
cd "$(dirname "$0")"
mkdir -p fixtures
cargo run --manifest-path ../../tools/script-parity/Cargo.toml --release --locked --example compare_native -- fixtures "$PWD/fixtures"
# The native fixture generator writes RGBA reference outputs too. The game
# probe calculates those from the actual Rust module at runtime; only the
# command bytes are embedded.
python3 - <<'PY'
from pathlib import Path
source = Path('../../tools/script-parity/fixtures/GpuRaster2D.ys').read_text()
pos = source.rfind('\n}')
assert pos >= 0
Path('src/GpuRaster2D.ys').write_text('using Yog.Native;\n\n' + source[:pos] + '''

    public record RasterResult(i8[] Rgba);
    [Provide("vlsi-raster-parity:render_2d")]
    static RasterResult Answer(i32 width, i32 height, i32[] commands) {
        return new RasterResult(Render2D(width, height, move commands));
    }
''' + source[pos:])
PY
