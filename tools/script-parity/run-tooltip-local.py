#!/usr/bin/env python3
"""Verify the actual non-game native export / generated YS tooltip path."""
import argparse
import base64
import json
import os
from pathlib import Path
import re
import shutil
import subprocess

ROOT = Path(__file__).resolve().parents[2]
LOCALES = ("en_us", "ru_ru", "zh_cn")
TIERS = ("wood", "stone", "gold", "iron", "diamond", "netherite")
KEYS = ("chip.info", "chip.ports", "chip.no_ports", "screen.workbench.design_tier",
        *(f"tier_{tier}" for tier in TIERS))
PLACEHOLDER = re.compile(r"\{(\w+)\}")


def run(args, **kwargs):
    return subprocess.run([str(x) for x in args], cwd=ROOT, check=True, **kwargs)


def value(data, key):
    entry = data[key]
    return entry if isinstance(entry, str) else entry["value"]


def locale_fixture(yog, out):
    sources = []
    for locale in LOCALES:
        filename = "Strings.yres" if locale == "en_us" else f"Strings.{locale}.yres"
        source = run([yog, "data", "text", ROOT / "resources" / filename],
                     capture_output=True, text=True).stdout
        sources.append(json.loads(source))
    params = {key: list(dict.fromkeys(PLACEHOLDER.findall(value(sources[0], key))))
              for key in KEYS}
    encode = lambda text: base64.b64encode(text.encode()).decode()
    rows = []
    for locale, source in zip(LOCALES, sources):
        for key in KEYS:
            raw = value(source, key)
            pattern = PLACEHOLDER.sub(lambda match: f"%{params[key].index(match[1]) + 1}$s",
                                      raw.replace("%", "%%"))
            rows.append("\t".join((locale, "yog-vlsi." + key, encode(raw), encode(pattern))))
    out.write_text("\n".join(rows) + "\n", encoding="utf-8")


def java_inputs(out):
    sources = ROOT / "obj/script-generated/jvm"
    inputs = out / "java-inputs"
    inputs.mkdir()
    paths = []
    for source in sorted(sources.rglob("*.g.java")):
        name = re.search(r"^public final class (\w+)", source.read_text(encoding="utf-8"), re.M)
        if name is None:
            raise ValueError(f"No public class: {source}")
        path = inputs / (name[1] + ".java")
        if path.exists():
            raise ValueError(f"Duplicate generated class: {path}")
        shutil.copyfile(source, path)
        paths.append(path)
    if not paths:
        raise ValueError("No generated Java; use the matching source-built Yog compiler")
    return paths


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("out", type=Path)
    parser.add_argument("--yog", default=os.environ.get("YOG", "yog"))
    parser.add_argument("--api", required=True, type=Path)
    parser.add_argument("--jdk", default=os.environ.get("JAVA_HOME"), type=Path, required=not os.environ.get("JAVA_HOME"))
    args = parser.parse_args()
    out, api, jdk = args.out.resolve(), args.api.resolve(), args.jdk.resolve()
    out.mkdir(parents=True, exist_ok=False)
    if not api.is_file():
        raise FileNotFoundError(api)
    with (out / "check.log").open("w") as log:
        run([args.yog, "check"], stdout=log, stderr=subprocess.STDOUT)
    with (out / "frames.log").open("w") as log:
        run(["cargo", "test", "--manifest-path", ROOT / "obj/Cargo.toml", "--locked",
             "--lib", "tooltip_exports_use_native_frames", "--", "--nocapture"],
            stdout=log, stderr=subprocess.STDOUT)
    locale_fixture(args.yog, out / "locales.tsv")
    sources = java_inputs(out)
    classes = out / "classes"
    classes.mkdir()
    probe = Path(__file__).resolve().parent / "tooltips/TooltipProbe.java"
    suffix = ".exe" if os.name == "nt" else ""
    with (out / "javac.log").open("w") as log:
        run([jdk / "bin" / ("javac" + suffix), "--release", "17", "-encoding", "UTF-8",
             "-cp", api, "-d", classes, *sources, probe], stdout=log, stderr=subprocess.STDOUT)
    result = run([jdk / "bin" / ("java" + suffix), "-cp", os.pathsep.join(map(str, (api, classes))),
                  "dev.yog.api.TooltipProbe", out / "frames.log", out / "locales.tsv"],
                 capture_output=True, text=True)
    (out / "parity.log").write_text(result.stdout, encoding="utf-8")
    print(result.stdout.strip())


if __name__ == "__main__":
    main()
