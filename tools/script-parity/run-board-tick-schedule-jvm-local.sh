#!/usr/bin/env bash
# Verify actual authored round-robin scheduling and nanosecond budgets.
set -euo pipefail
exec "$(dirname "$0")/run-authored-services-jvm-local.sh" \
    BoardTickScheduleParity src/board/services/BoardTickSchedule.ys
