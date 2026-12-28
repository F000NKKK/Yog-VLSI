#!/usr/bin/env bash
# Compare the actual host mask-gathering paths with generated Yog Script.
# Neighbor sampling is represented by four precomputed flags, not game FPS.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
base=${BASE:-0e3eda09957673cb0180669f6319774e7845ac4d}
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
git show "$base:src/vm/wire.rs" > "$work/old.rs"
python3 - "$work" <<'PY'
from pathlib import Path
import sys
p=Path(sys.argv[1])
block=Path('src/Simulation/Native/block.rs').read_text()
a=block.index('#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]\npub enum Facing')
b=block.index('    /// A quarter turn',a)
parts=[block[a:b]+'}\n']
for name,path in [('old',p/'old.rs'),('new',Path('src/Simulation/Native/wire.rs'))]:
    s=path.read_text().split('pub(super) fn wire_shape(&self, i: u32) -> u8 {',1)[1].split('\n    }',1)[0]
    s=s.replace('self.wire_turns(i, h)','flags[h.index()]').replace('self.wire_turns(i, direction)','flags[direction.index()]')
    parts.append(f'#[inline(never)]\nfn {name}(flags:[bool;4])->u8 {{'+s+'\n}')
parts.append(r'''
use std::{hint::black_box,time::Instant};
fn measure(f:fn([bool;4])->u8, data:&[[bool;4]])->f64 {
    let start=Instant::now();
    let mut sum=0u32;
    for _ in 0..256 {
        for &flags in data { sum=sum.wrapping_add(u32::from(f(black_box(flags)))); }
    }
    black_box(sum);
    start.elapsed().as_secs_f64()*1e9/(data.len()*256) as f64
}
fn main(){
    let mut data=Vec::new();
    let mut state=0x5eedu32;
    for i in 0..16 {
        let f=std::array::from_fn(|b| i&(1<<b)!=0);
        assert_eq!(old(f),new(f));
    }
    for _ in 0..4096 {
        state=state.wrapping_mul(1664525).wrapping_add(1013904223);
        data.push(std::array::from_fn(|b| state&(1<<(b+16))!=0));
    }
    let(mut a,mut b)=(Vec::new(),Vec::new());
    for _ in 0..9 { a.push(measure(old,&data));b.push(measure(new,&data));b.push(measure(new,&data));a.push(measure(old,&data)); }
    a.sort_by(f64::total_cmp);b.sort_by(f64::total_cmp);
    println!("16 exact masks; old median {:.3} ns, generated median {:.3} ns (mask gather + normalization only)",a[9],b[9]);
}
''')
(p/'main.rs').write_text('\n'.join(parts))
PY
rustc --edition 2024 -O --crate-type=rlib --crate-name yog_script_native \
    obj/script-generated/rust/src/Simulation/Wires/Models/WireShape.g.rs -o "$work/libyog_script_native.rlib"
rustc --edition 2024 -O "$work/main.rs" --extern "yog_script_native=$work/libyog_script_native.rlib" -o "$work/bench"
"$work/bench"
