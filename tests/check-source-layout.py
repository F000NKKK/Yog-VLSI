#!/usr/bin/env python3
"""Check domain paths, manifest selections and generated UI/native inputs."""
import argparse
import re
import tomllib
from pathlib import Path

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--generated", action="store_true", help="check the generated workspace too")
args = parser.parse_args()
root = Path(__file__).resolve().parents[1]
src = root / "src"
errors = []
files = sorted(p for p in src.rglob("*") if p.is_file())


def require(condition, detail):
    if not condition:
        errors.append(detail)


# The only loose source is the temporary Rust entry point.
require(all(p.name == "lib.rs" for p in src.iterdir() if p.is_file()), "loose root source file")
for generic in ("Models", "Systems", "Services", "Views", "ViewModels", "Tests", "Tooltips"):
    require(not (src / generic).exists(), f"generic root directory: {generic}")

# Case-only collisions break Windows and default macOS filesystems.
seen = set()
for p in files:
    key = p.relative_to(src).as_posix().casefold()
    require(key not in seen, f"case-insensitive duplicate: {p.relative_to(root)}")
    seen.add(key)

manifest = tomllib.loads((root / "yog.toml").read_text())
script = manifest.get("script", {})
for name in script.get("files", {}):
    p = (root / name).resolve()
    require(p.is_file() and p.is_relative_to(src), f"stale script target: {name}")
require(not script.get("imports"), "VLSI must use automatic exports, not manual import snapshots")
require("yog-pipes" in manifest.get("dependencies", {}).get("exports", {}),
        "missing Yog Pipes export dependency")

screen_ids = set()
for p in src.rglob("*.yui"):
    match = re.search(r'<Screen\s+id="([^"]+)"', p.read_text())
    require(match is not None, f"screen without stable ID: {p.relative_to(src)}")
    if match:
        name = match[1]
        require(name not in screen_ids, f"duplicate screen ID: {name}")
        screen_ids.add(name)

# Relative Rust sources and UI references must point at their actual owners.
relative = re.compile(r'(?:#\[path\s*=\s*"|\binclude(?:_str|_bytes)?!\(")([^"\n]+)"')
for p in src.rglob("*.rs"):
    text = p.read_text()
    for match in relative.finditer(text):
        require((p.parent / match[1]).is_file(), f"{p.relative_to(src)}: missing {match[1]}")
    for match in re.finditer(r'ui_include!\("([^"]+)"\)', text):
        name = match[1]
        require((src / f"{name}.yui").is_file(), f"missing YUI {name}")
        if args.generated:
            require((root / "obj/generated" / f"{name}.g.rs").is_file(), f"missing generated YUI {name}")

if args.generated:
    pipes = root / "obj/script-generated/imports/YogPipes.g.ys"
    require(pipes.is_file(), "missing automatically generated Yog Pipes declarations")
    if pipes.is_file():
        require("NetworkInfo(" in pipes.read_text(), "missing automatically imported network service")
    for name, target in script.get("files", {}).items():
        if target in ("rust", "shared"):
            fragment = root / "obj/script-generated/rust" / Path(name).with_suffix(".g.rs")
            require(fragment.is_file(), f"missing generated native input: {name}")

if errors:
    raise SystemExit("\n".join(errors))
print(f"PASS domain layout: {len(files)} source files, {len(screen_ids)} unique screen IDs, "
      f"{len(script.get('files', {}))} target paths, {len(script.get('imports', []))} import snapshots")
