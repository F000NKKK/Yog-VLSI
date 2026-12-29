#!/usr/bin/env bash
set -euo pipefail
exec "$(dirname "$0")/run-authored-services-jvm-local.sh" \
    BoardScreenSessionParity src/Board/Services/BoardScreenSession.ys
