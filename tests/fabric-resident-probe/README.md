# Resident service game probe

This standalone test mod is opt-in. It never activates the resident path in
production VLSI, edits blocks or inventories, or needs a player. Install only
in a disposable, loopback-only server. It uses typed SDAT requests over
`yog_api::call_export`, not the isolated Java pipe test.

## Setup

Known combinations from the local setup:

- VLSI `9e5b9b18943c8d406c1f56811e8a8e58cae44c88`
- Yog Pipes `76460d0124f3215291475173f82f28defad14790`, exports 0.15.0
- Official Loader beta.8 Fabric 1.19.2, source
  `5c549655f67d73d1867a8cb772027ffb14618531`,
  `yog-fabric-0.7.0-beta.8+1.19.2.jar`, SHA256
  `3a2aa48e11f780640b1cd1711e05d09ab8fc0f560c5e44050d62ea81a6cb5ef3`.
  Public artifacts support JNI startup but deliberately omit hot reload.
- Fabric Loader 0.15.11, Fabric API 0.77.0+1.19.2, Minecraft 1.19.2
  server SHA1 `f69c284232d7c7580bd89a5a4931c3581eae1378`.
- Yog CLI 0.61.0, Rust 1.100.0, JDK 21 with `javac --release 17`.

Use a normal installed Loader SDK and pinned toolchain where possible. If
working on a machine without a packaged SDK, an isolated SDK directory may
contain the exact game artifact as `java-api/build/libs/yog-java-api.jar`
and a copy of the Loader's `fabric/gradle.properties` and
`fabric/versions/1.19.2.properties`; set `[sdk] loader = "/absolute/path"`
in the test-only Yog home's `local.toml`. This compiles against the same
Java API classes used in the test server, restricting packaging to 1.19.2.

With the above CLI and SDK selected, run from the checked-out Pipes and VLSI
directories, then from this probe directory:

```sh
YOG_TARGETS=linux-x86_64 yog build debug --dev
```

Copy each resulting `.yog` package to the disposable server's `yog-mods/`
directory. Place Loader Fabric beta.8 and matching Fabric API jars in
`mods/`. Do not copy any real world or reuse a production instance.

## Run

Create the test instance yourself and accept the Minecraft EULA before
launching. The runner does not accept it or alter server configuration.
Use only plain, unescaped `key=value` properties, including:

```properties
server-ip=127.0.0.1
server-port=25589
level-name=vlsi-fixture-world
enable-query=false
enable-rcon=false
online-mode=false
```

Choose an unused, unprivileged game port. Mark **only**
the disposable server directory:

```sh
touch /absolute/path/to/test-server/.vlsi-resident-test-root
VLSI_PROBE_MODE=startup ./run-local.sh /absolute/path/to/test-server /absolute/path/to/yog-vlsi.yog
```

This mode stops after a successful JNI startup marker; the final runner
marker is `VLSI-RESIDENT JNI startup PASS`. It never opens the development
control channel. For re-running an existing disposable instance, restore
the plain properties above first: Minecraft rewrites some values with
escape sequences after startup.

For lifecycle testing, use a **local development Loader**. At the exact
Loader source checkout, build the Linux runtime with its development
feature, which enables the loopback control listener:

```sh
cd /absolute/path/to/Yog-Mod-Loader/rust
cargo build --locked -p yog-runtime --features dev
```

With a normal dev Loader available, use it. If only the official Fabric
artifact is installed, a local test-only copy can use the exact same
release Java/resources and the dev Linux x86_64 native runtime. This does
not change or publish the official jar. The following command checks the
official hash, rejects signed/duplicate-native jars and verifies that all
other entry bytes remain unmodified. Substitute absolute locations:

```sh
python3 - /path/to/official.jar /path/to/rust/target/debug/libyog_runtime.so /path/to/test-dev.jar <<'PY'
import hashlib, pathlib, sys, zipfile
original, runtime, output = map(pathlib.Path, sys.argv[1:])
assert output.resolve() != original.resolve() and not output.exists()
assert hashlib.sha256(original.read_bytes()).hexdigest() == "3a2aa48e11f780640b1cd1711e05d09ab8fc0f560c5e44050d62ea81a6cb5ef3"
key = "natives/linux-x86_64/libyog_runtime.so"
with zipfile.ZipFile(original) as src, zipfile.ZipFile(output, "x") as dst:
    assert src.namelist().count(key) == 1
    assert not any(n.startswith("META-INF/") and n.endswith((".SF", ".RSA", ".DSA")) for n in src.namelist())
    for info in src.infolist():
        dst.writestr(info, runtime.read_bytes() if info.filename == key else src.read(info))
with zipfile.ZipFile(original) as src, zipfile.ZipFile(output) as dst:
    assert src.namelist() == dst.namelist()
    assert all(src.read(n) == dst.read(n) for n in src.namelist() if n != key)
    assert dst.read(key) == runtime.read_bytes() and src.read(key) != dst.read(key)
PY
```

Install only the dev Loader jar (not both) in the disposable server and
choose an unused control port distinct from its game port:

```sh
VLSI_PROBE_MODE=reload VLSI_PROBE_CONTROL_PORT=25590 ./run-local.sh /absolute/path/to/test-server /absolute/path/to/yog-vlsi.yog
```

The VLSI package argument is the hot-reload input. Copy the same package
into test-server/yog-mods beforehand along with Pipes and the probe. The
runner checks that the package is named `yog-vlsi.yog` and exactly matches
the installed file. A successful reload recreates the provider generation
without mixing an unrelated code change into the lifecycle test.
The default launch is `java -Xms512m -Xmx2g -jar fabric-server-launch.jar nogui`.
If the server uses an offline, locally staged Fabric runtime, pass the
explicit launch command after `--`:

```sh
VLSI_PROBE_MODE=reload VLSI_PROBE_CONTROL_PORT=25590 ./run-local.sh /absolute/path/to/test-server /absolute/path/to/yog-vlsi.yog -- \
    java -Xms512m -Xmx2g -Dfabric.gameJarPath=server.jar \
    -cp 'fabric-libs/*:server.jar' net.fabricmc.loader.impl.launch.knot.KnotServer nogui
```

In reload mode the runner creates a private temporary marker and console FIFO, a fresh
control token and log, and sets `YOG_CONTROL_SOCKET` to the authenticated
loopback TCP endpoint `127.0.0.1:VLSI_PROBE_CONTROL_PORT` (not a Unix path).
The exact Loader source `rust/crates/yog-runtime/src/mods/control_socket.rs`
requires a loopback SocketAddr and token, and `rust/crates/yog-hot-reload/src/control.rs`
uses TcpStream. The `yog control` CLI checks the HotReloadDone response;
the runner never retries uncertain swaps. It starts the game, waits for the startup PASS, sends actual `yog control
hot-reload` for VLSI only, then triggers the reload check with its own
marker. It stops the server and retains the log path. Each wait or control
call is bounded (default 180 seconds; override with
`VLSI_PROBE_TIMEOUT_SECONDS`). Only exit status 0 together with both
server markers and its final lifecycle PASS means success:

```text
VLSI-RESIDENT START PASS: actual JNI open/advance/snapshot/close
VLSI-RESIDENT RELOAD PASS: old epoch rejected, fresh lease works
```

A FAIL, missing provider, missing PASS, abnormal server exit, failed
control command or timeout is not successful. A normal resource
`/reload` alone does not prove script-provider replacement.

## Verified game evidence

Local Linux x86_64 / Rust 1.100 / JDK 21, real Minecraft 1.19.2 Fabric
server; no player, no real world. The probe passed `yog check`, Rustfmt,
strict Clippy and actual packaging. These package hashes identify the
exact successful test artifacts (not a promise of reproducible binaries):

| Package | SHA256 |
| --- | --- |
| Pipes | `062032a85918cbff83db28cfe5d92dc7c0eaa8e74a879e65925a76a6c05de543` |
| VLSI | `904589e8ea5f96fc6743a449f9777dd92593bb1dcc9595062e1bcc05de8f1644` |
| Probe | `5a4a5bc5f8af3968e2384fb312a4e3d37d1a3e8b21b5afddb64168ea5c8cf5a4` |

Public unmodified beta.8, startup-only run: server loaded all three
native mods and actual VLSI script providers. It reported
`Done (2.823s)!`, `VLSI-RESIDENT START PASS: actual JNI open/advance/snapshot/close`
and a graceful shutdown; runner exit 0. A prior full lifecycle attempt
correctly failed with connection refused because the published runtime
does not include the dev control listener.

Local dev runtime from the same exact Loader source:
`b3ce1fad5240dd7729a4945f41528e776a89a28922b255e8000261b3d46b7873`.
Test-only Fabric jar (all other entry payloads verified unchanged):
`924281202ac7dee50b38d86aa8e9c9e8d222feb27b9925296a850f4e1a7b189d`.
The actual server loaded all three mods, reported `Done (2.058s)!`,
and completed both lifecycle checks:

```text
VLSI-RESIDENT START PASS: actual JNI open/advance/snapshot/close
yog-vlsi: ok
Yog Script: yog-vlsi reloaded
hot-reloaded mod yog-vlsi
VLSI-RESIDENT RELOAD PASS: old epoch rejected, fresh lease works
VLSI-RESIDENT lifecycle PASS (see server log)
```

The authenticated CLI returned success, the old generation was rejected,
a new independent lease worked, and the server stopped with all test
dimensions saved; runner exit 0. The earlier unmodified runner also
passed six mock failure/success flows and loopback TCP validation; those
are separate from actual Minecraft proof. Neither this dedicated server
probe nor the native/JVM parity tests establishes client UI, gameplay or
all supported circuit kinds. Native production dispatch remains unchanged.

### Dynamic geometry probe

The probe now starts a second lease using the motion service. It
asserts sticky piston extension/retraction, changing packed geometry,
exact cell state, invalid-frame rejection and mode isolation. After
authenticated hot reload it checks that the old motion epoch is rejected
and a fresh motion lease restores the expected geometry.

Latest local artifacts (Linux x86_64, exact beta.8 Java API, Fabric
1.19.2 only, Rust 1.100, JDK 21):

| Package | SHA256 |
| --- | --- |
| Pipes | `7cabf0feca032c2aed0a053758bb0681f494d86e4864c7043b24614ca1d8a541` |
| VLSI | `522c96f5cd12af08da9551fe3426d2aaab9c9ef20869550eee6ac0e2b4c004d0` |
| Probe | `c82a047d6f311a5676860bd502dfb02a7b945f506c2a6307284dbbb857c54e83` |

Exact source dev runtime SHA256:
`b9c4dbd0d54eebbe3fb9293c51f9a1a8cef4ac415ac14bb98cb21bacd71c2db5`.
Test-only Fabric jar SHA256:
`0d6cc6463ec28e9ca9ddde5e67b3ef58dca4dfe25c530e7bd31eb38c9c0e14f2`.
Both runs exited 0 after graceful save and shutdown. The public jar
passed both startup markers; the dev jar additionally passed both
reload markers:

```text
VLSI-MOTION START PASS: actual JNI dynamic geometry and rejected frame
VLSI-RESIDENT START PASS: actual JNI open/advance/snapshot/close
VLSI-MOTION RELOAD PASS: old epoch rejected and fresh geometry restored
VLSI-RESIDENT RELOAD PASS: old epoch rejected, fresh lease works
```

The public release jar was not modified. The test did not cover other
Minecraft versions, actual player interaction or rendered client UI.

### Combined inventory checkpoint probe

The native fixture in `src/inventory_fixture.rs` contains the exact
initial, extended, retracted and re-extended VM frames and results.
The ordinary native test `game_probe_frames_match_native_vm` verifies
these against actual VM execution (including slot IDs/counts, RNG and
all cell fields). The probe sends the same data through generated
typed JNI exports, checks invalid updates leave state unchanged, then
reopens from the authoritative extended frame after hot reload.

To regenerate the fixture from the real VM (only when the board
scenario deliberately changes), run from the VLSI root:

```sh
VLSI_INVENTORY_PROBE_SOURCE="$(realpath tests/fabric-resident-probe/src/inventory_fixture.rs)" \
  cargo test --locked --manifest-path obj/Cargo.toml --lib \
  native::vm::tests::script_batch::resident::inventory::export_inventory_probe -- --ignored --exact
rustfmt --edition 2024 tests/fabric-resident-probe/src/inventory_fixture.rs
```

Latest actual Linux x86_64 Fabric 1.19.2 run, exact Loader beta.8
Java API, JDK 21, Rust 1.100, CLI 0.61:

| Package | SHA256 |
| --- | --- |
| Pipes | `f03dcdf29471031b21d6a878c10fee80d79b8f7883096d5cad8bf400aec0faa9` |
| VLSI | `8a0ee710e59aecb085d9b8ccd6c2a6b503ea13e619dcdc4f780366fe4aaecf64` |
| Probe | `f4a7a9e1c0f6b0387b172f5131f7517cff9d473dc0907472831838622d9c1f5a` |

Exact-source dev runtime SHA256:
`002a0a78ad2eeedba03890db4bf9857af4699853638e1710bbded44fc47ea566`.
Test-only Fabric jar SHA256:
`5e50e51a8afad36343e717ee2972a8725be75a0b051016d253e0ef4f0e41d1b8`.
The original public artifact was verified unchanged; all other
entries of the dev copy were byte-identical. Both runs exited 0
with the test world saved. All existing static/motion/UI service
probe checks also passed. Dedicated game evidence:

```text
VLSI-INVENTORY START PASS: actual JNI native checkpoint, items, geometry and RNG
VLSI-INVENTORY RELOAD PASS: old lease rejected, authoritative inventory restored
VLSI-RESIDENT lifecycle PASS (see server log)
```

The startup marker was observed on both public and dev runtimes;
reload was tested only with the authenticated dev runtime and returned
`yog-vlsi: ok`. This is not a player/client or default gameplay test.
