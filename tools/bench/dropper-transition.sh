#!/usr/bin/env bash
# Compare the actual native VM dropper timer transition with generated Yog Script.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
base=${BASE:-cae36e610a26fe195adab572a61236dda044ed9e}
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
git show "$base:src/vm/components.rs" > "$work/old.rs"
python3 - "$work" <<'PY'
from pathlib import Path
import sys
p=Path(sys.argv[1])
parts=['#![crate_type="lib"]','const DROPPER_DELAY:u8=2;',
       '#[derive(Clone,Copy)] enum BlockType { Dropper { facing:u8, triggered:bool } }',
       '#[derive(Clone,Copy)] struct Cell { block:BlockType, timer:u8 }']
for name,path in [('old',p/'old.rs'),('new',Path('src/Simulation/Native/components.rs'))]:
    s=path.read_text()
    start=s.index('                let powered = self.piston_powered(i, facing) || self.received(i, true) > 0;')
    start=s.index('\n',start)+1
    end=s.index('\n            }',start)
    body=s[start:end]
    parts.append(f'#[unsafe(no_mangle)] pub fn {name}_transition(triggered:bool,powered:bool,timer:u8,facing:u8)->(bool,u8,u8) {{\n'
                 +'let cell=Cell{block:BlockType::Dropper{facing,triggered},timer};\nlet next={\n'+body
                 +'\n};let BlockType::Dropper{facing,triggered}=next.block; (triggered,next.timer,facing)\n}')
(p/'main.rs').write_text('\n'.join(parts)+'\n')
PY
cat > "$work/generated.rs" <<EOF2
include!(r#"$PWD/obj/script-generated/rust/src/Simulation/Inventory/Models/DropperTransition.g.rs"#);
EOF2
rustc --edition 2024 -O --crate-type=rlib --crate-name yog_script_native "$work/generated.rs" -o "$work/libyog_script_native.rlib"
rustc --edition 2024 -O --emit=asm "$work/main.rs" --extern "yog_script_native=$work/libyog_script_native.rlib" -o "$work/compare.s"
python3 - "$work/compare.s" <<'PY'
from pathlib import Path
import re,sys
asm=Path(sys.argv[1]).read_text()
if re.search(r'(?m)^\s*(?:\.set\s+(?:old_transition,\s*new_transition|new_transition,\s*old_transition)|old_transition\s*=\s*new_transition|new_transition\s*=\s*old_transition)\s*$',asm):
    print('old and new dropper transition compile to one identical function.')
else:
    print(asm)
    raise SystemExit('different instructions; inspect this target.')
PY
