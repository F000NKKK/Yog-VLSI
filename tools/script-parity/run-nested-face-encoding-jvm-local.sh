#!/usr/bin/env bash
# Verify the production unsigned face clamping and persisted nibble layout.
set -euo pipefail
exec "$(dirname "$0")/run-authored-services-jvm-local.sh" \
    NestedFaceEncodingParity src/Simulation/Nested/Models/NestedFaceLevels.ys
