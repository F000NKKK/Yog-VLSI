#!/usr/bin/env bash
# Compile and verify the actual shared child execution policy.
set -euo pipefail
exec "$(dirname "$0")/run-authored-services-jvm-local.sh" \
    NestedChildStepParity \
    src/simulation/nested/models/NestedChildOutcome.ys \
    src/simulation/nested/services/NestedChildStepPolicy.ys
