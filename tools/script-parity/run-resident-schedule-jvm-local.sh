#!/usr/bin/env bash
# Verify actual authored resident scheduling and tick consumption on the JVM.
set -euo pipefail
exec "$(dirname "$0")/run-authored-services-jvm-local.sh" \
    ResidentScheduleParity \
    src/Simulation/Resident/Services/ResidentTickState.ys \
    src/Simulation/Resident/Services/ResidentStepSchedule.ys
