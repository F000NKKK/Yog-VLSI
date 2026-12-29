#!/usr/bin/env bash
# Compile and verify the actual authored nested-run schedule on JVM.
set -euo pipefail
exec "$(dirname "$0")/run-authored-services-jvm-local.sh" \
    NestedRunScheduleParity \
    src/Simulation/Nested/Services/NestedRunSchedule.ys
