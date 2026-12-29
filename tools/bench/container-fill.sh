#!/usr/bin/env bash
# Compare the old and generated single-precision accumulation on the same
# already-resolved slot pairs. Host hash lookups and Minecraft are not timed.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
base=${BASE:-128a8c61f52e1bfb527dd1833c99c14632759287}
git show "$base:src/vm/items.rs" > "$work/old.rs"
python3 - "$work" <<'PY'
from pathlib import Path
import sys
p=Path(sys.argv[1])
old=(p/'old.rs').read_text()
assert 'sum += n as f32 / max_stack(&self.items[id as usize]) as f32' in old
assert '(1.0 + sum / slots as f32 * f32::from(MAX_POWER - 1)).floor() as u8' in old
new=Path('src/simulation/native/items.rs').read_text()
assert 'fill.ys_AddFilled(' in new and 'fill.ys_AddEmpty()' in new
assert 'fill.ys_Signal(i32::from(MAX_POWER)).floor() as u8' in new
PY
cat > "$work/generated.rs" <<EOF2
include!(r#"$PWD/obj/script-generated/rust/src/simulation/inventory/models/ContainerFill.g.rs"#);
EOF2
rustc --edition 2024 -O --crate-type=rlib --crate-name yog_script_native "$work/generated.rs" -o "$work/libyog_script_native.rlib"
rustc --edition 2024 -O --emit="link=$work/bench,asm=$work/bench.s" tools/bench/container-fill.rs --extern "yog_script_native=$work/libyog_script_native.rlib"
"$work/bench"
# The generated calls must inline; no hot loop allocations or codegen ABI calls.
if grep -E 'call.*YsContainerFill' "$work/bench.s"; then
    echo "generated calls did not inline" >&2
    exit 1
fi
