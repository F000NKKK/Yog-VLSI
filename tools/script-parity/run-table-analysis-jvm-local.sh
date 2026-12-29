#!/usr/bin/env bash
# Verify the actual authored table exploration, including early abort order.
set -euo pipefail
exec "$(dirname "$0")/run-authored-services-jvm-local.sh" \
    TableAnalysisParity src/Compilation/Models/TableTransitionLayout.ys \
    src/Compilation/Models/TableAnalysisStep.ys src/Compilation/Models/TableAnalysisOutcome.ys \
    src/Compilation/Services/TableAnalysis.ys
