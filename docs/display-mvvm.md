# Display settings in Yog Script

The existing Rust Display view remains the default until a real Minecraft
client has been visually and interactively checked. The experimental view
is authored in `src/display/presentation/views/script/Display.yui` (`x:Class="Display"`),
`src/display/presentation/views/script/Display.ys` (typed code-behind screen actions and external service entry points) and
`src/display/presentation/view_models/DisplayViewModel.ys` (editable properties and effective values).
Yog CLI generates the Rust `obj/generated/display/presentation/views/script/Display.g.rs` adapter
and the JVM bridge; these are not maintained by hand.

## Opt in on a test client

Build using Yog CLI 0.61.0 and Loader 0.7.0-beta.8. Start the **client**
with `YOG_VLSI_SCRIPT_DISPLAY=1` and right-click a Display (or its picture)
in a disposable test world. Without the variable, or if the script provider
cannot load, the original Rust screen is used. Layout, static translated
resource labels and skin remain the same. Native passes the localized
dynamic channel summary template and channel/size constraints once per
open. The model calculates the effective channel and formats the summary
locally, without a separate native call for each property or keystroke.
The code-behind sends only the effective numeric size and first channel on Done. Enter in either text box uses the same checked code-behind, with the exact submitted text. The existing native target, server checks, packet format and snapshot fields are unchanged.

Both screens now normalize the first channel to
`1..=BUS_CHANNELS - CHANNELS + 1` (currently 1..239, spanning 18 channels
of the 256-channel bus). This fixes the unchecked addition in the old
summary and keeps the displayed range consistent with native configuration.
Size remains 1..MAX_SIZE (1024), with invalid size text falling back to
the opened size and invalid channel text falling back to one. The native
server checks the most recent opened target per player, exact Display
block ID and current stored settings, rejecting mismatched or out-of-range
submissions before configure. Break invalidates pending edits at the
removed target; leave and world load clear pending entries. A successful
validation consumes the edit. The existing channel-change behavior when
a requested resize does not fit remains unchanged. Packet and persisted
formats, geometry, GPU and rendering remain native and unchanged.

## Verification

Native tests in `src/display/presentation/native/tests.rs` cover actual packet schema
roundtrip, normalization, rejected dimension/position/ranges, exact block ID,
missing Display and changed stored settings. The generated native adapter
frame is checked in `src/display/presentation/native/script/tests.rs`.

The test-only disposable Fabric/Minecraft server probe
([instructions](../tests/fabric-resident-probe/README.md)) supports
`VLSI_DISPLAY_MVVM_PROBE=1` alongside the existing Port and resident
checks. It tests the actual generated typed bindings via native JNI on
Minecraft 1.19.2: both TwoWay values, localized dynamic summary including
каналы 239–256, invalid/overflow input, invalid load, reopen and Done
rejected because no client edit is open.

Verified locally with real Rust 1.100, Yog CLI 0.61.0 and JDK 21:
`yog check` generated six screens, 87 native tests passed (18 ignored),
strict Clippy and format verification passed; test probe Clippy passed.
The VLSI build produced the native library and Java17 scripts. The
successful local artifacts were:
- VLSI `c762dc7fcdcaf8e027ec6de41b2ca0648085e6a4120ab04300710378537e734a`
- Probe `b87eb01e0bc1542690a0c9f9deea90244b5f809a6f50171521ae16ee235c7ed6`
- Pipes 0.15.0 `aba6b5ae553dfe736b18862c40e89a284234373cf00e408cad104cd5254e9dd3`
- Public beta.8 Fabric JAR `3a2aa48e11f780640b1cd1711e05d09ab8fc0f560c5e44050d62ea81a6cb5ef3`

The public-release server logged `VLSI-DISPLAY-MVVM START PASS`,
`VLSI-PORT-MVVM START PASS` and `VLSI-RESIDENT START PASS` and the
runner exited 0 after a graceful stop and save.

For reload, the test-only dev Fabric JAR
`d173fb43047ea86e428206fa832251f6210170e80352800140203c4cda795e60`
replaced just the public JAR's native runtime entry with a local
`--features dev` build of exact Loader source 5c549655. All other entry
payloads were byte-identical; the public artifact was preserved. The real
authenticated CLI reload returned `yog-vlsi: ok` and the server logged
`VLSI-DISPLAY-MVVM RELOAD PASS`, `VLSI-PORT-MVVM RELOAD PASS` and
`VLSI-RESIDENT RELOAD PASS`. The lifecycle runner exited 0 after a
graceful stop and all dimensions saved. No production runtime was changed.

The current source SDK adds typed TextBox `on_submit` with operations
4 (size) and 5 (channel): existing operations 1 (size change),
2 (channel change) and 3 (Done), service addresses and snapshot field order
are unchanged. The generated native adapter differs only in the two new
TextSubmitted event routes/private dispatch methods and source-line comments.
The current authored Display, ViewModel and generated bridge can be compiled
with Java17 and executed on JDK21 with a controlled native boundary:

```sh
export JAVA_HOME=/path/to/jdk21
export YOG_LOADER_SOURCE=/path/to/Yog-Mod-Loader
export YOG_SCRIPT_GENERATOR="$YOG_LOADER_SOURCE/rust/target/debug/yog-script-generator"
export YOG_JAVA_API_JAR="$YOG_LOADER_SOURCE/java-api/build/libs/yog-java-api.jar"
bash tools/script-parity/run-display-codebehind-local.sh
```

This checks invalid load, TwoWay edits, localized summary, clamping,
invalid/overflow strings, actual Enter payload, rejected/accepted commit,
duplicate-submit guard and reopen. The controlled service records the exact
generated numeric request and returns a chosen authority outcome; it does not
contact Minecraft or modify world state. The earlier real-game probe
evidence above refers to the previous revision; the revised game probe
also exercises both submitted payloads when run against a matching build.

Remaining gate: a real rendered client must verify appearance, actual
successful submission and resize/no-room behavior, cancellation/reopen,
live language switching, legitimate/stale/forged edit rejection against
world state. These tests are not client gameplay, and no screenshot or
successful client edit is claimed. Keep the existing default until that
gate passes.
