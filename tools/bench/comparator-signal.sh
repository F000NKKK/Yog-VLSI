#!/usr/bin/env bash
# Compare the actual native VM comparator fragment to the generated YS record.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
base=${BASE:-5666069b4a11b7bdf3595db8351168efbb6a5b03}
temp=$(mktemp -d)
trap 'rm -rf -- "$temp"' EXIT
git show "$base:src/vm/components.rs" > "$temp/old.rs"
python3 - "$temp" <<'PY'
from pathlib import Path
import sys
p=Path(sys.argv[1])
functions=[]
for name,source in [('old',p/'old.rs'),('new',Path('src/simulation/native/components.rs'))]:
    text=source.read_text()
    comparator=text.index('BlockType::Comparator { mode, facing } =>')
    start=text.index('                let power = match mode' if name=='old' else '                let signal =',comparator)
    end=text.index('                Cell { power, ..cell }',start)
    body=text[start:end]
    functions.append(f'#[unsafe(no_mangle)]\npub fn {name}(back: u8, side: u8, subtract: bool) -> u8 {{\n'
                     '    let mode = if subtract { ComparatorMode::Subtract } else { ComparatorMode::Compare };\n'
                     +body+'    power\n}')
(p/'main.rs').write_text('#![crate_type="lib"]\nenum ComparatorMode { Compare, Subtract }\n'+'\n'.join(functions)+'\n')
PY
rustc --edition 2024 -O --crate-type=rlib --crate-name yog_script_native \
  obj/script-generated/rust/src/simulation/components/models/ComparatorSignal.g.rs \
  -o "$temp/libyog_script_native.rlib"
rustc --edition 2024 -O --emit=asm "$temp/main.rs" \
  --extern "yog_script_native=$temp/libyog_script_native.rlib" -o "$temp/compare.s"
python3 - "$temp/compare.s" <<'PY'
from pathlib import Path
import re,sys
asm=Path(sys.argv[1]).read_text()
if re.search(r'(?m)^\s*(?:\.set\s+(old,\s*new|new,\s*old)|old\s*=\s*new|new\s*=\s*old)\s*$',asm):
    print("Both source paths compiled to one identical function.")
else:
    print(asm)
    raise SystemExit("Functions were not merged; inspect this target's generated assembly.")
PY
