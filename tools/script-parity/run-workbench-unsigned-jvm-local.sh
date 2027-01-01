#!/usr/bin/env bash
set -euo pipefail
exec "$(dirname "$0")/run-authored-services-jvm-local.sh" \
    WorkbenchUnsignedParity src/workbench/models/MaterialBalance.ys \
    src/workbench/models/WorkbenchMaterialView.ys src/workbench/models/WorkbenchPresentation.ys \
    src/workbench/view_models/WorkbenchViewModel.ys
