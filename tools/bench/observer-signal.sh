#!/usr/bin/env bash
# Compare the actual native VM observer fragments with generated Yog Script.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
base=${BASE:-4e9794949012f90e31228f4425766b5531d52802}
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
git show "$base:src/vm/cell.rs" > "$work/old-cell.rs"
git show "$base:src/vm/components.rs" > "$work/old-components.rs"
python3 - "$work" <<'PY'
from pathlib import Path
import sys
p=Path(sys.argv[1])
parts=['#![crate_type="lib"]','const GOLDEN: u32=0x9E37_79B9;','const LOOKS_POWER_SHIFT:u32=24;',
       'const MAX_POWER:u8=15;', '#[derive(Clone,Copy)] struct Cell {power:u8,watched:u32}']
for name,cell,components in [('old',p/'old-cell.rs',p/'old-components.rs'),
                             ('new',Path('src/simulation/native/cell.rs'),Path('src/simulation/native/components.rs'))]:
    s=cell.read_text();start=s.index('        let c = self.block.code();')+len('        let c = self.block.code();\n')
    end=s.index('\n    }',start)
    parts.append(f'#[unsafe(no_mangle)] pub fn {name}_fingerprint(c:u64, shown:u32)->u32 {{\n'+s[start:end]+'\n}')
    s=components.read_text();start=s.index('                let looks = self.next(i, facing).looks();')+len('                let looks = self.next(i, facing).looks();\n')
    end=s.index('\n            }',start)
    body=s[start:end].replace('self.tick','tick')
    before,expr=body.split('                Cell {',1)
    parts.append(f'#[unsafe(no_mangle)] pub fn {name}_pulse(watched:u32, looks:u32, power:u8, tick:u64)->(u8,u32) {{\n'
                 +'let cell=Cell{power,watched};\n'+before+'let next=Cell {'+expr+';\n(next.power,next.watched)\n}')
(p/'main.rs').write_text('\n'.join(parts)+'\n')
PY
cat > "$work/generated.rs" <<EOF2
include!(r#"$PWD/obj/script-generated/rust/src/simulation/components/models/ObserverFingerprint.g.rs"#);
include!(r#"$PWD/obj/script-generated/rust/src/simulation/components/models/ObserverTransition.g.rs"#);
EOF2
rustc --edition 2024 -O --crate-type=rlib --crate-name yog_script_native "$work/generated.rs" -o "$work/libyog_script_native.rlib"
rustc --edition 2024 -O --emit=asm "$work/main.rs" --extern "yog_script_native=$work/libyog_script_native.rlib" -o "$work/compare.s"
python3 - "$work/compare.s" <<'PY'
from pathlib import Path
import re,sys
asm=Path(sys.argv[1]).read_text()
def instructions(label):
    body=re.search(rf'(?m)^{label}:\s*\n(.*?)^\.Lfunc_end\d+:',asm,re.S|re.M)
    if not body:return None
    lines=[line.strip() for line in body.group(1).splitlines() if line.strip() and not line.strip().startswith('.')]
    # Equality is symmetric. Canonicalize only operand order of cmp
    # immediately followed by cmove; leave every other instruction intact.
    for i,line in enumerate(lines[:-1]):
        match=re.fullmatch(r'cmpl\s+(%[a-z0-9]+),\s*(%[a-z0-9]+)',line)
        if match and lines[i+1].startswith('cmovel'):
            lines[i]='cmpl '+','.join(sorted(match.groups()))
    return lines
for name in ['fingerprint','pulse']:
    old,new='old_'+name,'new_'+name
    if re.search(rf'(?m)^\s*(?:\.set\s+(?:{old},\s*{new}|{new},\s*{old})|{old}\s*=\s*{new}|{new}\s*=\s*{old})\s*$',asm):
        print(name+': old and new compiled to one identical function.')
    elif instructions(old) is not None and instructions(old)==instructions(new):
        print(name+': same x86-64 instruction sequence (symmetric equality operands normalized).')
    else:
        print(asm)
        raise SystemExit(name+': different instructions; inspect this target.')
PY
