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


# The SDK owns the crate root. Native code is only the module graph and
# typed host adapter; domain code stays in the corresponding feature.
require({p.name for p in src.iterdir() if p.is_file()} == {"Mod.ys"}, "expected only authored Mod.ys at source root")
require("Lifecycle.Initialize(" in (src / "Mod.ys").read_text(), "root must delegate component registration")
require("Register(ref Registry registry, in Scope services)" in (src / "Mod.ys").read_text(), "expected the universal authored Mod contract")
require((src / "native/mod.rs").is_file(), "missing native module graph")
require(not (src / "native/entrypoint.rs").exists(), "obsolete host-owned entrypoint")
require(not (src / "native/exports.rs").exists(), "obsolete monolithic native exports")
for generic in ("models", "systems", "services", "views", "view_models", "tests", "tooltips"):
    require(not (src / generic).exists(), f"generic root directory: {generic}")

# Domain folders use a single lowercase snake_case style. Type filenames
# preserve their authored spelling, and platform-specific .github paths
# are outside the source tree.
for directory in src.rglob("*"):
    if directory.is_dir():
        require(re.fullmatch(r"[a-z][a-z0-9]*(?:_[a-z0-9]+)*", directory.name),
                f"non-snake_case source directory: {directory.relative_to(src)}")

# Case-only collisions break Windows and default macOS filesystems.
seen = set()
for p in files:
    key = p.relative_to(src).as_posix().casefold()
    require(key not in seen, f"case-insensitive duplicate: {p.relative_to(root)}")
    seen.add(key)

manifest = tomllib.loads((root / "yog.toml").read_text())
script = manifest.get("script", {})
require(script.get("files", {}).get("src/Mod.ys") == "rust", "missing native authored root target")
for name in script.get("files", {}):
    p = (root / name).resolve()
    require(p.is_file() and p.is_relative_to(src), f"stale script target: {name}")
require(not script.get("imports"), "VLSI must use automatic exports, not manual import snapshots")
require(not (src / "cables/services/PipeExports.ys").exists(), "obsolete manually declared Pipes exports")
for filename in ("BusReader.ys", "BusWriter.ys", "AnalogSideIo.ys",
                 "CableRefresh.ys", "NamedPortDiscovery.ys"):
    require(not (src / "cables/services" / filename).exists(),
            f"fragmented cable network service: {filename}")
require(not (src / "cables/models/PipePosition.ys").exists(), "obsolete duplicate Pipes wire record")
for filename in ("CableNetworkService.ys", "RedstonePortService.ys"):
    service = (src / "cables/services" / filename).read_text()
    require(not re.search(r"\bi32 x, i32 y, i32 z\b", service),
            f"world coordinates must use the SDK BlockPos: {filename}")
network = (src / "cables/services/CableNetworkService.ys").read_text()
require("RedstonePortService." not in network,
        "physical cable networks must not depend on the Redstone Port service")
require(not any('TryImport("yog-pipes:' in p.read_text() for p in src.rglob("*.ys")),
        "Pipes must use the generated dependency contract")
require("yog-pipes" in manifest.get("dependencies", {}).get("exports", {}),
        "missing Yog Pipes export dependency")

screen_ids = set()
for p in src.rglob("*.yui"):
    text = p.read_text()
    require('x:Class="' in text and 'x:ViewModel="' in text,
            f"screen without Yog Script code-behind: {p.relative_to(src)}")
    require('x:Registration="Manual"' in text, f"screen registration ownership: {p.relative_to(src)}")
    match = re.search(r'<Screen\s+id="([^"]+)"', text)
    require(match is not None, f"screen without stable ID: {p.relative_to(src)}")
    if match:
        name = match[1]
        require(name not in screen_ids, f"duplicate screen ID: {name}")
        screen_ids.add(name)

require(screen_ids == {"yog-vlsi:alu", "yog-vlsi:port", "yog-vlsi:display", "yog-vlsi:workbench"},
        "canonical screen set changed")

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
    graph = tomllib.loads((root / "obj/Cargo.toml").read_text())
    require(graph["lib"]["path"] == "generated/mod.g.rs", "crate root not generated")
    generated_root = (root / "obj/generated/mod.g.rs").read_text()
    require("YsMod::ys_ConfigureServices(builder)" in generated_root and
            "YsMod::ys_Register(registry, services)" in generated_root, "missing standard entrypoint")
    require("bind_WorkbenchHost" in generated_root and "native_entrypoint::" not in generated_root,
            "missing typed native imports or obsolete host callback")
    imports = root / "obj/script-generated/imports"
    for component in ("WorkbenchHost", "AluHost", "BoardHost", "PortHost",
                      "DisplayViewHost", "DisplayHost", "EditorHost", "CommandsHost",
                      "CablesHost", "ServerLifecycleHost"):
        require((imports / f"{component}.g.ys").is_file(), f"missing generated {component}")
        require(f"bind_{component}" in generated_root, f"missing direct binding {component}")
    require(not (imports / "NativeExports.g.ys").exists(), "obsolete monolithic declaration")
    require("native::board::server::setup" in generated_root, "missing direct board implementation")
    require("pub use native::*;" in generated_root, "missing native API reexports")
    require("yog_api::resources!();" in generated_root, "missing resource bindings")
    require("yog_api::content!();" in generated_root, "missing content bindings")
    require("yog_api::export_mod!(ScriptMod);" in generated_root, "missing generated ABI export")
    require("views/script/Port.g.rs" not in generated_root and
            "views/script/Display.g.rs" not in generated_root and
            "views/script/Alu.g.rs" not in generated_root, "duplicate script view ownership")
    pipes = root / "obj/script-generated/imports/YogPipes.g.ys"
    require(pipes.is_file(), "missing automatically generated Yog Pipes declarations")
    if pipes.is_file():
        for method in ("NetworkInfo", "Level", "Emit", "Refresh"):
            require(f"{method}(" in pipes.read_text(), f"missing automatically imported Pipes method {method}")
    for name, target in script.get("files", {}).items():
        if target in ("rust", "shared"):
            fragment = root / "obj/script-generated/rust" / Path(name).with_suffix(".g.rs")
            require(fragment.is_file(), f"missing generated native input: {name}")

if errors:
    raise SystemExit("\n".join(errors))
print(f"PASS domain layout: {len(files)} source files, {len(screen_ids)} unique screen IDs, "
      f"{len(script.get('files', {}))} target paths, {len(script.get('imports', []))} import snapshots")
