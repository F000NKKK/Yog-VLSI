#!/usr/bin/env bash
# Verify the authored display color conversion with the shared source pipeline.
set -euo pipefail
exec "$(dirname "$0")/run-authored-services-jvm-local.sh" \
    GraphicsColorParity src/graphics/color/DecodedRgb332.ys \
    src/graphics/color/RgbaPixel.ys
