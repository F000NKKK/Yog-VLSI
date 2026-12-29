#!/usr/bin/env bash
set -euo pipefail
exec "$(dirname "$0")/run-authored-services-jvm-local.sh" \
    BoardBusTopologyParity src/board/services/BoardBusTopology.ys
