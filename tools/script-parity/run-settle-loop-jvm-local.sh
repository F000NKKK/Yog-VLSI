#!/usr/bin/env bash
# Verify the actual authored native VM stabilization policy on the JVM.
set -euo pipefail
exec "$(dirname "$0")/run-authored-services-jvm-local.sh" \
    SettleLoopParity \
    src/Compilation/Models/CircuitFingerprint.ys \
    src/Simulation/Services/SimulationSettleLoop.ys
