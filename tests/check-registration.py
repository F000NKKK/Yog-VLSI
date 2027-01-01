#!/usr/bin/env python3
"""Compare entry-point registration of two actual VLSI native libraries.

Both libraries must be trusted local builds with the same source SDK.
No game, existing world, or network server is opened.
"""
import argparse
from collections import Counter
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess

from registration_trace import constructor_export_order, initialization_log_order

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--sdk", type=Path, required=True)
parser.add_argument("--baseline", type=Path,
                    help="optional previous library; otherwise verify the candidate alone")
parser.add_argument("--candidate", type=Path, required=True)
parser.add_argument("--offline", action="store_true")
parser.add_argument("--allow-constructor-export-order", action="store_true",
                    help="allow only unordered, unique post-content export declarations")
parser.add_argument("--allow-initialization-log-order", action="store_true",
                    help="allow only the exact initialization log to follow SDK providers")
args = parser.parse_args()
root = Path(__file__).resolve().parents[1]
sdk = args.sdk.resolve()
crates = sdk / "rust/crates"
work = root / "obj/registration-probe"
work.mkdir(parents=True, exist_ok=True)
(work / "Cargo.toml").write_text(f"""
[package]
name = "vlsi-registration-probe"
version = "0.1.0"
edition = "2024"
publish = false

[[bin]]
name = "vlsi-registration-probe"
path = {json.dumps(str(root / "tests/registration-probe/probe.rs"))}

[dependencies]
yog-abi = {{ path = {json.dumps(str(crates / "yog-abi"))} }}
yog-api = {{ path = {json.dumps(str(crates / "yog-api"))} }}
libloading = "0.9"
""", encoding="utf-8")
shutil.copyfile(sdk / "rust/Cargo.lock", work / "Cargo.lock")
command = ["cargo", "run", "--quiet", "--manifest-path", str(work / "Cargo.toml")]
if args.offline:
    command.append("--offline")


def trace(library, port, display):
    env = dict(os.environ, YOG_VLSI_SCRIPT_PORT=str(port), YOG_VLSI_SCRIPT_DISPLAY=str(display))
    result = subprocess.run(command + ["--", str(library.resolve())],
                            cwd=root, env=env, text=True, capture_output=True)
    if result.returncode:
        raise RuntimeError(f"probe failed ({result.returncode}):\n{result.stderr}\n{result.stdout}")
    if "panicked" in result.stderr or "registration panicked" in result.stderr:
        raise RuntimeError(result.stderr)
    lines = [line.removeprefix("TRACE\t") for line in result.stdout.splitlines()
             if line.startswith("TRACE\t")]
    assert lines, "no actual ABI registration"
    return lines




flag_independent = None
for port in (0, 1):
    for display in (0, 1):
        previous = trace(args.baseline or args.candidate, port, display)
        candidate = trace(args.candidate, port, display)
        raw_order_equal = previous == candidate
        if args.allow_initialization_log_order:
            previous = initialization_log_order(previous)
            candidate = initialization_log_order(candidate)
        if args.allow_constructor_export_order:
            previous = constructor_export_order(previous)
            candidate = constructor_export_order(candidate)
        if previous != candidate:
            for index, (left, right) in enumerate(zip(previous, candidate)):
                if left != right:
                    raise SystemExit(f"port={port}, display={display}, trace #{index}:\n{left}\n{right}")
            raise SystemExit(f"trace length changed: {len(previous)} != {len(candidate)}")
        if flag_independent is None:
            flag_independent = candidate
        else:
            assert candidate == flag_independent, "obsolete view opt-in changed registration"
        counts = Counter(line.split("\t", 1)[0] for line in candidate)
        assert counts["on"] > 0 and counts["provide"] > 0 and counts["content"] > 0
        assert counts["command"] > 0 and counts["descriptor"] == counts["provide"]
        assert counts["call"] == counts["content"] + counts["command"] + counts["descriptor"]
        assert any(line.startswith("on\tyog:event/server/game/tick\t") for line in candidate)
        assert any(line.startswith("on\tyog:event/server/life/started\t") for line in candidate)
        assert any(line.startswith("on\tyog:event/server/life/saving\t") for line in candidate)
        # One render/input pair per enabled view, none for disabled ones.
        # This also detects accidental double registration by the generator.
        for view, enabled in (("port", 1), ("port-script", 0), ("display", 1), ("display-script", 0), ("alu", 1)):
            for event in ("client/render/ui", "client/ui/input/pre"):
                prefix = f"on\tyog:event/{event}/yog-vlsi:{view}\t"
                assert sum(line.startswith(prefix) for line in candidate) == enabled
        for service in ("script_port_begin", "script_port_end", "script_port_commit",
                        "script_display_begin", "script_display_end", "script_display_commit",
                        "script_alu_begin", "script_alu_end", "script_alu_clear"):
            assert sum(line.startswith(f"provide\tyog-vlsi:{service}\t")
                       for line in candidate) == 1, service
        logs = [bytes.fromhex(line.split("\t", 2)[2])
                for line in candidate if line.startswith("emit\tyog:event/log/record\t")]
        assert len(logs) == 2, "unexpected log records during registration"
        assert b"[yog-vlsi] initializing" in logs[0]
        assert b"[yog-vlsi] ready." in logs[1]
        digest = hashlib.sha256("\n".join(candidate).encode()).hexdigest()
        allowed = []
        if args.allow_initialization_log_order:
            allowed.append("initialization log")
        if args.allow_constructor_export_order:
            allowed.append("unique constructor-export order")
        order = "exact" if raw_order_equal else " / ".join(allowed) + " only"
        print(f"PASS port={port}, display={display}: {dict(counts)}, {order}, SHA256 {digest}")
