#!/usr/bin/env bash
# Verify the authored accounting service with the shared source pipeline.
set -euo pipefail
exec "$(dirname "$0")/run-authored-services-jvm-local.sh" \
    JournalBudgetParity src/Simulation/Resident/Services/JournalBudget.ys
