#!/usr/bin/env bash
# Verify the authored simulation batch with the shared source pipeline.
set -euo pipefail
exec "$(dirname "$0")/run-authored-services-jvm-local.sh" \
    SimulationBatchParity src/Simulation/Resident/Services/SimulationBatch.ys
