#!/usr/bin/env bash
# Verify the actual resident output projection against an independent JVM oracle.
set -euo pipefail
exec "$(dirname "$0")/run-authored-services-jvm-local.sh" \
    ResidentOutputsParity \
    src/simulation/resident/services/ResidentOutputs.ys
