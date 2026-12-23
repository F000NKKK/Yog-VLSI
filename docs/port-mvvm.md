# Port settings in Yog Script

The existing Rust Port screen remains the default until a real Minecraft
client has been visually and interactively checked. The equivalent
experimental screen is authored in:

- `src/Views/Port.yui` (`x:Language="YogScript"`)
- `src/Views/Port.ys` (typed code-behind service entry points)
- `src/ViewModels/PortViewModel.ys` (state and commands)
- `src/Models/PortMode.ys` (native-compatible domain mode)

Yog CLI generates the Rust `obj/generated/Views/Port.g.rs` adapter and Java
bridge. Neither is maintained by hand. The original widget/layout/theme and
localization keys are retained. The localized title is supplied at open;
the VM owns label, mode, channel text, visibility and command state.

## Opt in on a test client

Build the mod with Yog CLI 0.61.0 and Loader 0.7.0-beta.8. Start the game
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

Native tests in `src/ui/port/tests.rs` cover actual packet schema
roundtrip, normalization and malformed submissions (including forged
dimensions/positions/port kinds). The generated Rust adapter frame is
checked by a separate test in `src/ui/port/script/tests.rs`.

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

Remaining gate: launch a real client, check the rendering, click and edit
every mode and channel, cancel/reopen, change language, and verify an
actual valid server edit plus malicious/stale packet rejection against
world state. No screenshot or successful client-side submission is
claimed here. Keep the existing default until that gate passes.
