# Workbench presentation on Yog Script

The Workbench's presentation computation now has an authored
workbench/view_models/WorkbenchViewModel.ys, a workbench/models/MaterialBalance.ys object and
separate typed presentation records. workbench/views/script/Workbench.ys is only the
transport entry point required by Loader beta.8 ([Provide] must be static).
All calculations belong to the instance, with no global model state.

## Current scope

The original inventory screen and Rust-generated renderer remain in place.
Beta.8's script-YUI generator does not yet support the Workbench's dynamic
column height (the resource vials) or cost-row label color. Replacing those
bindings with a visual approximation would not preserve the screen. The
full YUI conversion is deferred until these binding targets are supported.
Native inventory slots, resource stores, cost calculation, blueprint
commands, world changes, packet and persistence formats are unchanged by
this presentation-only change. The existing native server remains the
only authority for fabrication. No new server edit permission is
introduced by the projection.

To try the projection, start a disposable Minecraft client with
YOG_VLSI_SCRIPT_WORKBENCH=1. Without that variable the original view-model
calculation is used. On each new server-provided BenchState, the native
view model requests a single typed script presentation with the stored
and required amounts, catalog units, chip-slot status and vial dimensions.
The script handles compact amount text, required amount text, logarithmic
vial height, per-resource affordability and the combined fabrication
availability. Native formats the localized labels and retains the actual
resource inventory, slots, commands and prices. Getters read the cached
result without calling into JNI per widget. A missing or malformed reply
falls back to the native presentation, not an earlier stale snapshot.
Native validates the count, vial range and affordability against the
original state; a script reply cannot enable fabrication without the
stored material and free chip slot.

Balances use typed `u64` arrays end to end. The JVM generator converts the
unsigned carrier directly to an exact decimal, preserving the complete
range through `u64::MAX` without a signed-value adapter in VLSI. Prices
are neither rounded nor sent as floating-point numbers. Only visual vial
heights use floats. The authored-source JVM test
`tools/script-parity/run-workbench-unsigned-jvm-local.sh` compares 6,144
projections to an independent integer reference, including unsigned
extrema, unit sizes and the fabrication gates.

## Session protocol

Each accepted inventory opening gets a monotonic, nonzero server session ID.
The client opens its own screen generation and binds it to the existing live
watcher. The server echoes that generation in snapshots and requires both
it and the authoritative server session in commands. Reopening or replacing
a bench at the same coordinates is a new session; an old packet cannot edit
it or clear its draft. Closing invalidates the client's generation, so even
a snapshot queued after closing cannot re-enable commands. A new generation
can accept a lower server session after reconnecting.
Both client and server must run the same mod build for this packet schema.
The host regression suite covers replacement, delayed state, stale requests,
close, generation binding/wrap, server identity exhaustion and exact unsigned
packet round trips.

## Historical beta.8 verification

Yog CLI 0.61.0 from Loader source 5c549655, actual Rust 1.100, JDK 21
compiling Java17 scripts; yog check, 90 native tests passed (18 existing
ignored), native formatting and strict Clippy passed for both mod and probe.
Native tests exercise signed frame roundtrip, validation and use/fallback
of the projection in the original Workbench view model. The real compiled
Java class also ran directly with unsigned extrema and compact amounts.

The disposable Fabric 1.19.2 probe from
[tests/fabric-resident-probe](../tests/fabric-resident-probe/README.md)
adds VLSI_WORKBENCH_MVVM_PROBE=1. It compares 312 generated JVM rows
per invocation with the native arithmetic contract, including four
material bases, all compact thresholds, u64::MAX, both sides of i64::MAX,
no-design/full-chip gates, malformed arrays and invalid basis. The typed
record is exchanged via the real native service bus, not a mock.

Exact test packages:
- VLSI 04771b69da8fd83ae738c2a4194e6d944c35a578e5cc57159fb67ecc111a91fa
- Probe 28779638c55c54887a553106cc223da70154568565b207b85cde2fd14a16a90e
- Pipes 08321d08398e933f81c80347c0110491bacf1e58a46d2913c9a2de2eb4f2fda0
- Official beta.8 Fabric JAR 3a2aa48e11f780640b1cd1711e05d09ab8fc0f560c5e44050d62ea81a6cb5ef3
- Exact beta.8 source dev native runtime 9794e67aa2880ac7a1480d682c0ff8edd07bf762a443940edfba60cd06e11039
- Separate test-only dev JAR 5ef20ec28a0a2678025b78455ed228cd57ef45786193664378584849a183a525 (only native entry replaced, all other entry payloads verified identical).

The official server reported WORKBENCH, PORT, DISPLAY and RESIDENT START
PASS. The exact-source development server accepted the authenticated CLI
hot reload, loaded the replacement provider and reported all four RELOAD
PASS markers. The probe did not open an actual inventory screen or
change a real player's inventory. This is native/JVM and dedicated-server
parity, not a rendered client verification. Keep the legacy default until
client rendering and interaction can be checked.
