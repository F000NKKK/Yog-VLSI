#!/usr/bin/env python3
"""Build an actual generated VLSI boundary probe against a source SDK."""
import argparse
import json
from pathlib import Path
import shutil
import subprocess

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--sdk", type=Path, required=True, help="Yog-Mod-Loader source checkout")
parser.add_argument("--profile", choices=["debug", "release", "both"], default="both")
parser.add_argument("--probe", choices=["pipe-import", "redstone-port"], default="pipe-import")
parser.add_argument("--offline", action="store_true")
args = parser.parse_args()
root = Path(__file__).resolve().parents[1]
crates = args.sdk.resolve() / "rust" / "crates"
native = root / "obj" / "yog-script-native"
if not (crates / "yog-api" / "Cargo.toml").is_file() or not (native / "Cargo.toml").is_file():
    parser.error("generate VLSI with the source SDK before running this probe")
probe_name = args.probe + "-probe"
source = root / "tests" / probe_name / "probe.rs"
work = root / "obj" / probe_name
work.mkdir(parents=True, exist_ok=True)
def quoted(path):
    return json.dumps(str(path))
extra = 'yog-pipes = { package = "yog_pipes_exports", version = "=0.15.0" }'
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
yog-api = {{ path = {quoted(crates / "yog-api")}, features = ["to-server"] }}
yog-abi = {{ path = {quoted(crates / "yog-abi")} }}
{extra}
yog-script-native = {{ path = {quoted(native)} }}

[patch.crates-io]
yog-api = {{ path = {quoted(crates / "yog-api")} }}
yog-di = {{ path = {quoted(crates / "yog-di")} }}
""", encoding="utf-8")
shutil.copyfile(args.sdk.resolve() / "rust" / "Cargo.lock", work / "Cargo.lock")
profiles = ("debug", "release") if args.profile == "both" else (args.profile,)
for profile in profiles:
    command = ["cargo", "run", "--manifest-path", str(work / "Cargo.toml")]
    if args.offline:
        command.append("--offline")
    if profile == "release":
        command.append("--release")
    subprocess.run(command, cwd=root, check=True)
