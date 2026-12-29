#!/usr/bin/env bash
# Inject the smoke hook only into a new disposable source tree.
set -euo pipefail
root=$(realpath "$(dirname "$0")/../..")
out=$(realpath -m "${1:?New disposable VLSI directory}")
[[ ! -e "$out" && "$out" != "$root" && "$out" != "$root/"* ]] || { echo "Expected a new directory outside the VLSI checkout" >&2; exit 1; }
mkdir "$out"
tar -C "$root" --exclude=.git --exclude=obj --exclude=bin --exclude=.vscode --exclude=target -cf - . | tar -C "$out" -xf -
cp "$root/tests/installed-chip-probe/installed_probe.rs" "$out/src/Board/Native/installed_probe.rs"
python3 - "$out" <<'PY'
from pathlib import Path
import sys
root=Path(sys.argv[1])
def change(path, old, new):
    p=root/path
    s=p.read_text()
    assert s.count(old)==1, (path, old)
    p.write_text(s.replace(old,new,1))
change("src/Board/Native/mod.rs", "mod chip_simulation;", "mod chip_simulation;\nmod installed_probe;\npub(crate) fn verify_installed_probe() -> bool { installed_probe::verify() }")
change("src/Infrastructure/Lifecycle/Native/mod.rs", "            board::load,", '            || { board::load(); if !board::verify_installed_probe() { yog_api::error!("VLSI-INSTALLED FAIL"); } },')
change("src/Simulation/Native/resident/mod.rs", "#[cfg(test)]\npub(crate) use checkpoint::inventory_checkpoint;", "pub(crate) use checkpoint::inventory_checkpoint;")
change("src/Simulation/Native/resident/chip.rs", "    #[cfg(test)]\n    pub(crate) fn live(", "    pub(crate) fn live(")
change("src/Simulation/Native/resident/chip.rs", "    #[cfg(test)]\n    pub(crate) fn verify_checkpoint(", "    pub(crate) fn verify_checkpoint(")
change("src/Simulation/Native/resident/chip.rs", "    #[cfg(test)]\n    pub(crate) fn into_native(", "    pub(crate) fn into_native(")
PY
printf 'Prepared test-only copy: %s\n' "$out"
