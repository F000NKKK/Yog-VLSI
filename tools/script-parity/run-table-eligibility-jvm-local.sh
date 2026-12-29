#!/usr/bin/env bash
# Verify actual authored classification and short-circuit order.
set -euo pipefail
exec "$(dirname "$0")/run-authored-services-jvm-local.sh" \
    TableEligibilityParity src/simulation/cells/models/BlockCode.ys \
    src/compilation/services/TableEligibility.ys
