#!/usr/bin/env bash
# Run after yog-script-compiler check; compare the actual adapters and emitted native types.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
base=${BASE:-65d72828af139f3d8627ddee918d8b2bee05086e}
temp=$(mktemp -d)
trap 'rm -rf -- "$temp"' EXIT
git show "$base:src/vm/cell.rs" > "$temp/old-source.rs"
python3 - "$temp" <<'PY'
from pathlib import Path
import sys
p=Path(sys.argv[1])
for name,source in [('old',p/'old-source.rs'),('new',Path('src/simulation/native/cell.rs'))]:
    text=source.read_text()
    start=text.index('pub(super) fn pack_faces')
    end=text.index('pub(super) const AIR',start)
    adapter=text[start:end].replace('pub(super) fn pack_faces','pub fn pack_faces').replace('fn face_level','pub fn face_level')
    prefix='use super::Facing;\n'
    if name=='old':
        prefix+='const MAX_POWER: u8 = 15;\nconst FACE_BITS: u32 = 4;\nconst FACE_MASK: u32 = (1 << FACE_BITS) - 1;\n'
    (p/(name+'.rs')).write_text(prefix+adapter)
PY
cat obj/script-generated/rust/src/simulation/nested/models/{NestedFaceLevels,PackedNestedFaces}.g.rs > "$temp/generated.rs"
cp tools/bench/nested-face-levels.rs "$temp/main.rs"
rustc --edition 2024 -O --crate-type=rlib --crate-name yog_script_native "$temp/generated.rs" -o "$temp/libyog_script_native.rlib"
rustc --edition 2024 -O "$temp/main.rs" --extern "yog_script_native=$temp/libyog_script_native.rlib" -o "$temp/bench"
if (( $# == 0 )); then "$temp/bench"; else for cpu in "$@"; do echo "cpu $cpu"; taskset -c "$cpu" "$temp/bench"; done; fi
