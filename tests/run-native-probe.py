#!/usr/bin/env python3
"""Build an actual generated VLSI boundary probe against a source or released SDK."""
import argparse
import json
from pathlib import Path
import shutil
import subprocess
import tomllib

parser = argparse.ArgumentParser(description=__doc__)
sdk = parser.add_mutually_exclusive_group(required=True)
sdk.add_argument("--sdk", type=Path, help="Yog-Mod-Loader source checkout")
sdk.add_argument("--registry", action="store_true", help="use the generated workspace registry lock, without source SDK overrides")
parser.add_argument("--profile", choices=["debug", "release", "both"], default="both")
parser.add_argument("--probe", choices=["pipe-import", "redstone-port", "network-registration"], default="pipe-import")
parser.add_argument("--offline", action="store_true")
args = parser.parse_args()
root = Path(__file__).resolve().parents[1]
native = root / "obj" / "yog-script-native"
if not (native / "Cargo.toml").is_file():
    parser.error("generate VLSI before running this probe")
probe_name = args.probe + "-probe"
source = root / "tests" / probe_name / "probe.rs"
work = root / "obj" / (f"released-{probe_name}" if args.registry else probe_name)
work.mkdir(parents=True, exist_ok=True)
def quoted(path):
    return json.dumps(str(path))
extra = 'yog-pipes = { package = "yog_pipes_exports", version = "=0.15.0" }'
if args.registry:
    lock = root / "obj" / "Cargo.lock"
    with lock.open("rb") as file:
        packages = tomllib.load(file)["package"]

    def version(name):
        matches = [p for p in packages if p["name"] == name]
        if len(matches) != 1 or not matches[0].get("source", "").startswith("registry+"):
            parser.error(f"expected a unique registry package {name} in generated Cargo.lock")
        return matches[0]["version"]

    dependencies = f"""
yog-api = {{ version = "={version('yog-api')}", features = ["to-server"] }}
yog-abi = "={version('yog-abi')}"
"""
    version("yog-kit")
    extra = f'yog-pipes = {{ package = "yog_pipes_exports", version = "={version("yog_pipes_exports")}" }}'
    patches = ""
else:
    crates = args.sdk.resolve() / "rust" / "crates"
    if not (crates / "yog-api" / "Cargo.toml").is_file():
        parser.error("--sdk must point to a Yog-Mod-Loader source checkout")
    lock = args.sdk.resolve() / "rust" / "Cargo.lock"
    dependencies = f"""
yog-api = {{ path = {quoted(crates / "yog-api")}, features = ["to-server"] }}
yog-abi = {{ path = {quoted(crates / "yog-abi")} }}
"""
    patches = f"""
[patch.crates-io]
yog-api = {{ path = {quoted(crates / "yog-api")} }}
yog-di = {{ path = {quoted(crates / "yog-di")} }}
"""
(work / "Cargo.toml").write_text(f"""
[package]
name = "vlsi-{probe_name}"
version = "0.1.0"
edition = "2024"
publish = false

[[bin]]
name = "probe"
path = {quoted(source)}

[dependencies]
{dependencies}
{extra}
yog-script-native = {{ path = {quoted(native)} }}
{patches}
""", encoding="utf-8")
shutil.copyfile(lock, work / "Cargo.lock")
profiles = ("debug", "release") if args.profile == "both" else (args.profile,)
for profile in profiles:
    command = ["cargo", "run", "--manifest-path", str(work / "Cargo.toml")]
    if args.offline:
        command.append("--offline")
    if profile == "release":
        command.append("--release")
    subprocess.run(command, cwd=root, check=True)
