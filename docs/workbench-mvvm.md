# Workbench presentation on Yog Script

The Workbench uses the authored `views/script/Workbench.yui`,
`views/script/Workbench.ys` and `view_models/WorkbenchViewModel.ys`.
The generated screen host owns the model and calls its open/close hooks
and action handlers. The original Rust ViewModel and opt-in presentation
fallback have been removed. The design keeps the inventory layout, slot
filters, dynamic vial height, dynamic cost-row color and server protocol.

## Current scope

The model owns the editing session, draft, tier/template selection, material
presentation, affordability and command construction. The remaining native
client adapter supplies localized catalog names, typed snapshots and validated
packet routing. The native server still owns actual inventory, fabrication,
authorization and persistence. No client command grants new permissions.

Balances use typed `u64` fields and exact decimal computations. Only visual
vial heights use floats. The authored-source regression
`tools/script-parity/run-workbench-codebehind-local.sh` generates the actual
YUI and resource bindings, builds them with JDK 21, evaluates the real binding
operations and lifecycle, and decodes command frames with the SDK codec at a
controlled transport boundary. It also checks 6,144 unsigned projections
against an independent reference, including `u64::MAX`.
This is a generated-code regression, not a Minecraft rendering or gameplay test.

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
