#!/usr/bin/env bash
# Verify the actual resident journal and its owned frame services on the JVM.
set -euo pipefail
exec "$(dirname "$0")/run-authored-services-jvm-local.sh" \
    ResidentJournalParity \
    src/simulation/resident/models/ResidentReplay.ys \
    src/simulation/resident/services/SimulationBatch.ys \
    src/simulation/resident/services/JournalBudget.ys \
    src/simulation/resident/services/ConfirmedBatch.ys \
    src/simulation/resident/services/ResidentJournal.ys
