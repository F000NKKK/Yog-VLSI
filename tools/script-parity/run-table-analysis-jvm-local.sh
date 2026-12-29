#!/usr/bin/env bash
# Verify the actual authored table exploration, including early abort order.
set -euo pipefail
exec "$(dirname "$0")/run-authored-services-jvm-local.sh" \
    TableAnalysisParity src/compilation/models/TableTransitionLayout.ys \
    src/compilation/models/TableAnalysisStep.ys src/compilation/models/TableAnalysisOutcome.ys \
    src/compilation/services/TableAnalysis.ys
