#!/usr/bin/env bash
# Verify the actual resident journal and its owned frame services on the JVM.
set -euo pipefail
exec "$(dirname "$0")/run-authored-services-jvm-local.sh" \
    ResidentJournalParity \
    src/Simulation/Resident/Models/ResidentReplay.ys \
    src/Simulation/Resident/Services/SimulationBatch.ys \
    src/Simulation/Resident/Services/JournalBudget.ys \
    src/Simulation/Resident/Services/ConfirmedBatch.ys \
    src/Simulation/Resident/Services/ResidentJournal.ys
