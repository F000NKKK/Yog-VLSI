#!/usr/bin/env bash
set -euo pipefail
# The production ViewModel now depends on the generated YUI and resources.
exec "$(dirname "$0")/run-workbench-codebehind-local.sh"
