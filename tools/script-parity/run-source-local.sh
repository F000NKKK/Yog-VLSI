#!/usr/bin/env bash
# Test this mod against an unpublished Loader checkout, without changing its
# checked-in manifest/lock or substituting handwritten simulation code.
set -euo pipefail
cd "$(dirname "$0")/../.."
: "${YOG_LOADER_SOURCE:?Point to a checked-out Yog-Mod-Loader repository}"
root=$(pwd -P)
loader=$(cd "$YOG_LOADER_SOURCE" && pwd -P)
"${YOG_COMPILER:-yog}" check
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir -p "$work/tools/script-parity" "$work/obj"
cp -R tools/script-parity/{src,fixtures,examples,Cargo.toml,Cargo.lock} "$work/tools/script-parity/"
ln -s "$root/src" "$work/src"
ln -s "$root/obj/yog-script-native" "$work/obj/yog-script-native"
python3 - "$work/tools/script-parity/Cargo.toml" "$loader/rust/crates" <<'PY'
import json
import pathlib
import sys

manifest = pathlib.Path(sys.argv[1])
crates = pathlib.Path(sys.argv[2])
names = {"yog-script-analyze", "yog-script-run", "yog-script-java"}
lines = manifest.read_text().splitlines()
for index, line in enumerate(lines):
    name = line.partition("=")[0].strip()
    if name in names:
        lines[index] = f"{name} = {{ path = {json.dumps(str(crates / name))} }}"
manifest.write_text("\n".join(lines) + "\n")
PY
CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$root/tools/script-parity/target}" \
    cargo test --manifest-path "$work/tools/script-parity/Cargo.toml" "$@"
