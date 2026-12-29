#!/usr/bin/env bash
# Compare the actual native mover timer guards/writes with generated Yog Script.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
base=${BASE:-85295b71867864cfa56a42ebbb9bcee787e8f429}
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
git show "$base:src/vm/items.rs" > "$work/old.rs"
python3 - "$work" <<'PY'
from pathlib import Path
import sys
p=Path(sys.argv[1])
parts=['#![crate_type="lib"]', 'struct Cell { timer:u8 }']
for name,path in [('old',p/'old.rs'),('new',Path('src/simulation/native/items.rs'))]:
    s=path.read_text().split('pub(super) fn move_items',1)[1]
    constructor=s[s.index('            let timer ='):s.index('            match cell.block')] if name=='new' else ''
    hopper=s.split('BlockType::Hopper { facing } => {',1)[1].split('                    if self.received',1)[0]
    hopper=hopper.replace('self.get_mut(i).timer','*out').replace('continue;','return false;')
    dropper=s.split('BlockType::Dropper { facing, .. } if ',1)[1].split('                        let to =',1)[0]
    dropper=dropper.replace('self.get_mut(i).timer','*out').replace(' => {',' {',1)
    for label,body in [('hopper',hopper+'true'),('dropper','if '+dropper+'true } else { false } } else { false }')]:
        parts.append(f'#[unsafe(no_mangle)] pub fn {name}_{label}(out:&mut u8)->bool {{\nlet cell=Cell{{timer:*out}};\n{constructor}\n{body}\n}}')
(p/'main.rs').write_text('\n'.join(parts)+'\n')
PY
cat > "$work/generated.rs" <<EOF2
include!(r#"$PWD/obj/script-generated/rust/src/simulation/inventory/models/ItemMoverTimer.g.rs"#);
EOF2
rustc --edition 2024 -O --crate-type=rlib --crate-name yog_script_native "$work/generated.rs" -o "$work/libyog_script_native.rlib"
rustc --edition 2024 -O --emit=asm "$work/main.rs" --extern "yog_script_native=$work/libyog_script_native.rlib" -o "$work/compare.s"
python3 - "$work/compare.s" <<'PY'
from pathlib import Path
import re,sys
asm=Path(sys.argv[1]).read_text()
for name in ['hopper','dropper']:
    a,b=f'old_{name}',f'new_{name}'
    if not re.search(rf'(?m)^\s*(?:\.set\s+(?:{a},\s*{b}|{b},\s*{a})|{a}\s*=\s*{b}|{b}\s*=\s*{a})\s*$',asm):
        print(asm)
        raise SystemExit(f'{name} differs; inspect this target.')
    print(f'{name}: old and generated timer fragment compile to one identical function.')
PY
