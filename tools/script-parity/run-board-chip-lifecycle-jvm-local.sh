#!/usr/bin/env bash
set -euo pipefail
exec "$(dirname "$0")/run-authored-services-jvm-local.sh" \
    BoardChipLifecycleParity src/board/services/BoardChipLifecycle.ys
