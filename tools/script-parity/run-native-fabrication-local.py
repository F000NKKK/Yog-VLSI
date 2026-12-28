#!/usr/bin/env python3
"""Compare two actual VLSI .yog artifacts locally on the real runtime.
The baseline must contain the JVM FabricationQuote provider; candidate must
contain the Rust-compiled one. No Minecraft launch or user world writes.
"""
import argparse
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import zipfile

ROOT = Path(__file__).resolve().parents[2]
FIXTURE = Path(__file__).resolve().parent / 'fabrication-native'


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ('baseline', 'native', 'compiler', 'generator', 'runtime', 'jdk', 'java-api', 'slf4j-api', 'slf4j-simple'):
        parser.add_argument(f'--{name}', required=True, type=Path)
    parser.add_argument('--platform', required=True, help='Host platform tag, e.g. linux-x86_64')
    args = parser.parse_args()
    suffix = '.exe' if os.name == 'nt' else ''
    jdk = args.jdk.resolve()
    java, javac = (jdk / 'bin' / f'{name}{suffix}' for name in ('java', 'javac'))
    compiler, generator, runtime, api, slf, simple = (getattr(args, name).resolve() for name in ('compiler', 'generator', 'runtime', 'java_api', 'slf4j_api', 'slf4j_simple'))
    for path in (args.baseline, args.native, compiler, generator, runtime, java, javac, api, slf, simple):
        if not path.is_file():
            parser.error(f'missing input: {path}')
    with tempfile.TemporaryDirectory(prefix='vlsi-native-fabrication-') as tmp:
        tmp = Path(tmp)
        probe = tmp / 'probe'
        shutil.copytree(ROOT / 'tests/forge-materials-probe', probe, ignore=shutil.ignore_patterns('obj', 'bin'))
        shutil.copyfile(FIXTURE / 'local_native_probe.rs', probe / 'src/local_native_probe.rs')
        with (probe / 'src/lib.rs').open('a', encoding='utf-8') as source:
            source.write('\nmod local_native_probe;\n')
        home = tmp / 'home'
        home.mkdir()
        env = dict(os.environ, YOG_HOME=str(home), YOG_TARGETS=args.platform, JAVA_HOME=str(jdk), PATH=str(jdk / 'bin') + os.pathsep + os.environ.get('PATH', ''))
        env.pop('YOG_PRODUCT_ID', None)
        with (probe / 'src/native_quote.g.rs').open('wb') as generated:
            subprocess.run([generator, 'script', ROOT / 'src/Fabrication/Services/FabricationQuote.ys'], env=env, stdout=generated, check=True)
        subprocess.run([compiler, 'build'], cwd=probe, env=env, check=True)
        classes = tmp / 'classes'
        classes.mkdir()
        cp = os.pathsep.join(map(str, (classes, api, slf, simple)))
        subprocess.run([javac, '-cp', cp, '-d', classes, FIXTURE / 'dev/yog/NativeBridge.java', FIXTURE / 'Probe.java'], check=True)
        for mode, artifact in (('baseline', args.baseline), ('native', args.native)):
            directory = tmp / mode
            directory.mkdir()
            shutil.copyfile(artifact, directory / 'yog-vlsi.yog')
            shutil.copyfile(probe / 'bin/vlsi-fabrication-parity.yog', directory / 'vlsi-fabrication-parity.yog')
            jar = directory / 'vlsi-jvm.jar'
            with zipfile.ZipFile(artifact) as package:
                jar.write_bytes(package.read('scripts/1.21.1/yog-vlsi.jar'))
            with zipfile.ZipFile(jar) as archive:
                has_jvm_quote = any('FabricationQuote' in name for name in archive.namelist())
                assert has_jvm_quote == (mode == 'baseline'), f'{mode}: wrong fabrication target'
            subprocess.run([java, '--enable-native-access=ALL-UNNAMED', '-cp', cp + os.pathsep + str(jar), 'Probe', runtime, directory, mode], cwd=tmp, env=env, check=True)


if __name__ == '__main__':
    main()
