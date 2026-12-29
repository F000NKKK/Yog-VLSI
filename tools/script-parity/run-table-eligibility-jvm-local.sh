#!/usr/bin/env bash
# Verify actual authored classification and short-circuit order.
set -euo pipefail
exec "$(dirname "$0")/run-authored-services-jvm-local.sh" \
    TableEligibilityParity src/Simulation/Cells/Models/BlockCode.ys \
    src/Compilation/Services/TableEligibility.ys
