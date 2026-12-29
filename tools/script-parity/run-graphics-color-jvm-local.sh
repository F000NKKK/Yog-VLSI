#!/usr/bin/env bash
# Verify the authored display color conversion with the shared source pipeline.
set -euo pipefail
exec "$(dirname "$0")/run-authored-services-jvm-local.sh" \
    GraphicsColorParity src/Graphics/Color/DecodedRgb332.ys \
    src/Graphics/Color/RgbaPixel.ys src/Graphics/Color/DisplayColorCodec.ys
