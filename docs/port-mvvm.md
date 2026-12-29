# Port settings in Yog Script

The existing Rust Port screen remains the default until a real Minecraft
client has been visually and interactively checked. The equivalent
experimental screen is authored in:

- `src/cables/port/views/script/Port.yui` (`x:Class="Port"`, `x:ViewModel="PortViewModel"`)
- `src/cables/port/views/script/Port.ys` (instance Done handler and typed service entry points)
- `src/cables/port/view_models/PortViewModel.ys` (state and mode-selection commands)
- `src/cables/port/models/PortMode.ys` (native-compatible domain mode)

Yog CLI generates the Rust `obj/generated/cables/port/views/script/Port.g.rs` adapter and Java
bridge. Neither is maintained by hand. The original widget/layout/theme and
localization keys are retained. The localized title is supplied at open;
the VM owns label, mode, channel text, visibility and command state. The
code-behind owns submission: `on_click="Done"` invokes the typed instance
handler using the exact same VM as the generated snapshot. The legacy
`script_port_load`/`script_port_commit` addresses remain unchanged.

## Opt in on a test client

Build the current source with the Loader source SDK that supports `x:Class`
(the public beta.9 SDK predates this change). Start the game
with the environment variable `YOG_VLSI_SCRIPT_PORT=1` in the **client**
process, then right-click a port in a disposable test world. Without that
variable, the existing Rust view is used; if the script provider fails to
load, the client falls back to the existing Rust screen.

The Rust bridge retains the server-provided dimension and position. Its
shared packet adapter trims the label and normalizes channel text exactly
as the legacy editor did (invalid/blank → 0, valid u16 clamped to
`BUS_CHANNELS`, chip ports have no channel). The packet and persisted
formats have not changed. The server verifies the most recent opened
target for that player, current block variant, mode, label length and
channel before applying an edit, and consumes the pending edit on success.
Pending targets are cleared on leave/world load. No script is trusted to
choose a world target.

## Validation

Native tests in `src/cables/port/native/tests.rs` cover actual packet schema
roundtrip, normalization and malformed submissions (including forged
dimensions/positions/port kinds). The generated Rust adapter frame is
checked by a separate test in `src/cables/port/native/script/tests.rs`.

The disposable Minecraft 1.19.2/Fabric server probe (see
[`tests/fabric-resident-probe`](../tests/fabric-resident-probe/README.md))
can also validate the compiled Java view model through the real native
service bus. Build both the mod and probe from this revision; add
`VLSI_PORT_MVVM_PROBE=1` to the probe invocation. This option tests actual
typed generated bindings at startup and again after dev hot reload without
a rendered client, player or world edits. With the opt-in Port check
disabled, the original resident lifecycle probe still works with the
prior recorded VLSI revision.

Verified locally with real Rust 1.100, Yog CLI 0.61.0 and JDK 21:
83 native tests passed (18 ignored), generated frame schema/packet tests
and strict Clippy passed. Actual packaged VLSI Native + Java17 scripts:
`be5f4aaebf318130f25b4e597d042543334061c368915b5fbb76df856011f552`;
test probe:
`fb290f60064bdb9c5b1091df469458e38e7513e96d4159702e5841a98b1efd76`.
These hashes identify the successful local artifacts. The dev Fabric server
reported both `VLSI-PORT-MVVM START PASS` and
`VLSI-PORT-MVVM RELOAD PASS` from the generated bindings and the resident
lifecycle runner exited 0. All three chip modes, both redstone modes,
TwoWay label/channel, checked and visible state, localized titles supplied
by the load frame, invalid load and reopen are exercised. Done without a
real client target safely remains uncommitted by the actual native service.

For the x:Class migration, locally run the actual authored Port and generated
bridge with the current source SDK and a **controlled native boundary**:

```sh
export JAVA_HOME=/path/to/jdk21
export YOG_LOADER_SOURCE=/path/to/Yog-Mod-Loader
export YOG_SCRIPT_GENERATOR="$YOG_LOADER_SOURCE/rust/target/debug/yog-script-generator"
export YOG_JAVA_API_JAR="$YOG_LOADER_SOURCE/java-api/build/libs/yog-java-api.jar"
bash tools/script-parity/run-port-codebehind-local.sh
```

The Java 17 compilation and actual JVM confirm invalid-load rejection, chip
and redstone mode/label/channel changes, same-session code-behind invocation,
rejected/accepted submission and duplicate-submit guard. This probe records
the generated service request in a test-only substitute for the native bus;
it does not claim delivery to Minecraft or world modification. The generated
native `cables/port/views/script/Port.g.rs` before and after the migration is byte-identical
(SHA256 `862349acded0c6319d5614c8f5e2dddef520616f61b5692f5e31759b0df9dc4e`).

Remaining gate: launch a real client, check the rendering, click and edit
every mode and channel, cancel/reopen, change language, and verify an
actual valid server edit plus malicious/stale packet rejection against
world state. No screenshot or successful client-side submission is
claimed here. Keep the existing default until that gate passes.
