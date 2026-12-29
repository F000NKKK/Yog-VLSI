#!/usr/bin/env bash
# Verify the actual line and triangle kernels after adopting Array.Copy.
set -euo pipefail
exec "$(dirname "$0")/run-authored-services-jvm-local.sh" \
    GraphicsRasterParity src/Graphics/Raster/RasterSegment.ys \
    src/Graphics/Raster/RasterTriangle.ys
