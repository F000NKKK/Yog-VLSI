# Port settings in Yog Script

The canonical `yog-vlsi:port` screen is authored in
`src/cables/port/views/script/Port.yui` and `Port.ys`. Both chip
and redstone ports use the same generated host; the native PortVm, alternate
screen ID and environment opt-in have been removed. The original widget
layout, theme, localization keys, and packet/persistence schema are retained.

The Yog Script model owns the localized title, label, mode, channel text,
visibility and submission readiness. A typed PortSnapshot contains only
editing data. The native adapter retains world identity and position: packet
arrival revokes the previous target and establishes a pending one,
`on_open` consumes it, and `on_close` revokes the active target without
discarding a newer pending target. A rejected packet leaves the editor
open; success consumes the target before closing. The server independently
checks the most recent target, current block variant, label, mode and
channel before applying an edit.

Build using the source SDK pinned in the benchmark workflow. The generated
bridge is not maintained by hand. Run the normal host tests and
`tools/script-parity/run-port-codebehind-local.sh` (see its environment
requirements) for actual generated JVM lifecycle and binding checks with
a controlled native transport. The Fabric resident probe may exercise
typed bindings without a native target through the diagnostic Load provider.

The real client still needs visual and interaction validation (all modes,
channel editing, cancellation/reopening, translated titles, and server
confirmation). Headless checks do not claim Minecraft rendering or a
player/world edit.

## Previous validation

The preceding opt-in version passed the disposable Fabric 1.19.2
headless binding tests at startup and after hot reload (no real client
interaction). Its historical evidence is retained in this file's Git history.
The current production screen changes lifecycle and wire contracts, so those
old game results must not be interpreted as validation of this revision.
