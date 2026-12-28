#!/usr/bin/env bash
# Compare the actual VM draw fragment with the compiled native YS record.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
base=${BASE:-11a2887c22a18ec28d53ed18e7f36c730cfcd2ae}
temp=$(mktemp -d)
trap 'rm -rf -- "$temp"' EXIT
git show "$base:src/vm/items.rs" > "$temp/old.rs"
python3 - "$temp" <<'PY'
from pathlib import Path
import re,sys
p=Path(sys.argv[1])
functions=[]
for name,source in [('old',p/'old.rs'),('new',Path('src/Simulation/Native/items.rs'))]:
    text=source.read_text()
    start=text.index('        self.rng = self' if name=='old' else '        let draw = yog_script_native::YsInventoryRandomState')
    end=text.index('\n        let Some((slot,',start)
    body=re.sub(r'self\s*\.rng','rng',text[start:end])
    functions.append(f'#[unsafe(no_mangle)]\npub fn {name}(mut rng: u64, count: usize) -> (u64, usize) {{\n'
                     '    if count == 0 { return (rng, 0); }\n'
                     +body+'\n    (rng, pick)\n}')
(p/'main.rs').write_text('#![crate_type="lib"]\n'+'\n'.join(functions)+'\n')
PY
rustc --edition 2024 -O --crate-type=rlib --crate-name yog_script_native \
  obj/script-generated/rust/src/Simulation/Inventory/Models/InventoryRandomState.g.rs \
  -o "$temp/libyog_script_native.rlib"
rustc --edition 2024 -O --emit=asm "$temp/main.rs" \
  --extern "yog_script_native=$temp/libyog_script_native.rlib" -o "$temp/draw.s"
python3 - "$temp/draw.s" <<'PY'
from pathlib import Path
import re,sys
asm=Path(sys.argv[1]).read_text()
if re.search(r'(?m)^\s*(?:\.set\s+(old,\s*new|new,\s*old)|old\s*=\s*new|new\s*=\s*old)\s*$',asm):
    print("Both source paths compiled to one identical function.")
else:
    print(asm)
    raise SystemExit("Functions were not merged; inspect this target's generated assembly.")
PY
