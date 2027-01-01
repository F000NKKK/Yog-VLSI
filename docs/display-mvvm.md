# Display settings in Yog Script

The canonical `yog-vlsi:display` screen is authored in
`src/display/presentation/views/script/Display.yui` and `Display.ys`.
`DisplayViewModel.ys` owns editable properties and effective values.
Yog generates both the Rust host adapter and JVM bridge. The old Rust
DisplayVm and the experimental screen ID have been removed.

## Ownership and editing

The native packet adapter uses the same generic Yog Kit `EditSession<T>`
as Port. The latest pending target is consumed by the generated open hook;
close revokes the active target; duplicate and stale submits cannot restore
an obsolete target. The screen receives one typed DisplaySnapshot on open.
The native adapter retains world identity and validates the outgoing packet;
the model computes and formats presentation values without native calls
per keystroke. Enter in either text box uses its actual submitted text.

The first channel is normalized to `1..=BUS_CHANNELS - CHANNELS + 1`
(currently 1..239, spanning 18 channels of the 256-channel bus). Size
remains 1..MAX_SIZE (1024). Invalid size falls back to the original size;
invalid channel falls back to one. The server still validates the most
recent target, exact block ID, current stored settings and ranges. Break,
leave and world loading invalidate pending edits as before. The network
and persisted formats, geometry, GPU and rendering remain unchanged.

## Verification

Run the native host tests and the generated JVM fixture using the
pinned source SDK and JDK 21:

```sh
export JAVA_HOME=/path/to/jdk21
export YOG_LOADER_SOURCE=/path/to/Yog-Mod-Loader
export YOG_SCRIPT_GENERATOR="$YOG_LOADER_SOURCE/rust/target/debug/yog-script-generator"
export YOG_JAVA_API_JAR="$YOG_LOADER_SOURCE/java-api/build/libs/yog-java-api.jar"
bash tools/script-parity/run-display-codebehind-local.sh
```

The JVM fixture uses the real SDK codec and a controlled transport. It
checks typed frames, editing, bounds, rejected/accepted submit, duplicate
submit, close and reopen. The Rust host tests validate the same frames
and existing server packet rules. Registration checks enforce exactly one
canonical Display and Port. A real rendered client still needs visual and
interactive verification; these tests do not launch Minecraft.

## Historical game evidence (before the canonical migration)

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
