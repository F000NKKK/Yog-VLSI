#!/usr/bin/env bash
# Verify the authored display lighting using the shared System.Numerics API.
set -euo pipefail
exec "$(dirname "$0")/run-authored-services-jvm-local.sh" \
    GraphicsLightingParity src/Graphics/Projection/ViewVertex.ys \
    src/Graphics/Lighting/FaceLighting.ys
