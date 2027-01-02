# VLSI Script parity harness

Run locally from the repository root with Rust 1.100.0:

```sh
yog check
cargo test --manifest-path tools/script-parity/Cargo.toml --locked --release
```

The generated `obj/yog-script-native` crate is deliberately linked by the
harness after `yog check`; this tests the real native Script unit rather
than reimplementing its geometry. Its Yog API matches this mod's version.

For development against a not-yet-published Loader compiler/interpreter,
run the isolated source harness (requires Python 3 and the matching
source-built compiler):

```sh
YOG_LOADER_SOURCE=/path/to/Yog-Mod-Loader \
  YOG_COMPILER=/path/to/yog-script-compiler \
  tools/script-parity/run-source-local.sh --offline --release
```

This does not rewrite the checked-in dependency manifest or lock. The
published beta.14 toolchain (CLI 0.64.1, analyze 0.8.6, run 0.7.2,
Java emitter 0.7.5) now supports the shared wire shape and directional
signal rules in the interpreter. The isolated source harness remains
available for future unpublished changes.


This isolated development-only crate uses pinned published interpreter and
analyzer versions. It imports the **actual** native
GPU module from `src/gpu`, rather than maintaining a second Rust oracle.
`fixtures/GpuRaster2D.ys` is the candidate 2D batch kernel. The tests compare
every RGBA byte with Rust (palette, clear/overwrite, all line octants,
clipping, degeneracy and 64 deterministic random frames), reject malformed
batches, and exercise the published Java source generator. The fixture
is not loaded by the current mod; moving it into production requires
compiled JVM execution and end-to-end service performance evidence.
The interpreter timings would not establish production JVM performance.

## Compiled JVM comparison (local)

Use a JDK 21, the Java API source of Yog Loader beta.7 (Java API tree
`3fb566bef51fbf779a292f0074d313edbcaec5fc`, Loader commit
`9e8e940a70616264a481015bc4c3064cff0471ae`), Substrate Data Java source
`908920c087c15b0ac1ed5efc9d89cdfb296bffb8`, and SLF4J API 2.0.9. Provide
`JAVA_HOME`, `YOG_JAVA_API_SRC`, `SUBSTRATE_JAVA_SRC`, and `SLF4J_JAR`,
then run `bash tools/script-parity/run-jvm-local.sh /tmp/vlsi-jvm-evidence`.
The script does not use mock Java classes: it compiles actual generated
Java against the real Java runtime source and checks all output bytes.
The same 64², 256² and 1024² fixtures use 64, 256 and 1024 commands
(excluding the initial clear), respectively, with clipped lines and pixels.

The optimized script generates a signed Java `byte[]` containing the
same RGBA bit patterns as native Rust, performs one bounds check/write per
line step and doesn't allocate a reference wrapper for each pixel. Neither
benchmark includes JNI or Minecraft. Do not select the runtime path from
these microbenchmarks alone: the native service bridge and actual game
integration must be measured independently.

## Wire attenuation

`src/simulation/wires/systems/WireScratch.ys` isolates the strongest-first wire attenuation
pass of `src/simulation/native/wire.rs`. The graph is compressed sparse-row adjacency over
active wires; the caller provides existing non-wire source levels. Its
16 intrusive buckets use one entry per wire, contiguous integer arrays and
no per-edge object allocation or service invocation. Old source entries
are moved rather than duplicated. The count is derived from the topology;
there is no fixed board-size limit in this kernel.

Five interpreter/analyzer/backend tests cover competing sources, finite
signal reach, disconnected and cyclic graphs, duplicate edges, malformed
inputs and 128 deterministic directed graphs. The comparison oracle uses
independent simultaneous relaxation rather than the bucket implementation.
This verifies attenuation on a supplied graph, **not** native topology,
component timers, the full VM, actual JVM execution or SIMD performance.
The next step is to feed real native VM topology and source snapshots into
both executors, then verify every resulting wire level in the compiled JVM.

## Native snapshots and JVM wire comparison (local)

With the same JDK and Java runtime dependency variables described above and
Yog CLI 0.60.0 on `PATH`, run these commands from the repository root:

```sh
bash tools/script-parity/run-wire-jvm-local.sh /tmp/vlsi-wire-evidence
bash tools/script-parity/run-wire-bench-local.sh /tmp/vlsi-wire-evidence
```

The first command creates a new evidence directory, checks the real mod,
exports actual source levels and topology using the native VM's `received`
and `wire_links`, then computes expected levels with `settle_wire`. The
export additionally checks each expected level against a true `step()`
on the unchanged Rust VM. The same binary fixture is passed to the actual
Java backend output compiled against the Loader beta.7 runtime source,
without JNI calls to the Rust implementation. The fixture covers empty
and isolated wires, steps, cut climbs, a removed wire, competing sources,
and eight successive steps on each of the 16, 64 and 256 grids, including
source removal. All files are local evidence rather than repository assets.

The second command is an explicitly local measurement, not a CI test.
Each board size uses its final pre-step snapshot. Both implementations use
2-second warmup and three 2-second samples; output is nanoseconds per pass.
The Rust spatial pass still discovers source levels and neighboring wires
from VM cells. The cached JVM pass already has dense topology and source
arrays; its timing includes input validation and temporary array allocation,
but not topology construction, source gathering, or native-JVM transport.
The two measurements describe different representation boundaries, so they
must not be treated as a full-VM speedup, or evidence of SIMD. Keep the
native runtime until the JVM also owns state, topology updates and timing.

Measured locally on 2026-12-23 with AMD EPYC 9V45, Rust 1.100.0 and
Temurin Java 21.0.13.1+2. The 28 native snapshots contain 259,729 wire
levels; every level matched compiled JVM output. The fixture SHA-256 was
`686e02115ed6505eed17b9dc592e0ce1db093517fd95ede132ca2e672dc39968`.
Median of three 2-second samples (microseconds):

| Grid edge | Active wires | Rust spatial pass | JVM cached graph |
|---:|---:|---:|---:|
| 16 | 112 | 9.890 | 0.760 |
| 64 | 1,888 | 144.622 | 11.627 |
| 256 | 30,464 | 1,425.242 | 110.224 |

This is an opportunity to retain topology in the JVM; rebuilding the graph
or crossing JNI on each tick could consume the savings. It is not a
measured speedup of an entire chip or Minecraft tick. The Java arrays are
primitive `int[]`; the generated method calls the Java array length helper,
not the native Yog service bus. SIMD and reusable workspace memory remain
separate measurements.

## Resident workspace

`WireWorkspace` owns its validated CSR graph and its scratch arrays. Graph
replacement builds an owned graph directly from board geometry, initializes
new state only on success and does not expose mutable levels. The independent
CSR input path copies caller arrays once. A pass borrows the sources,
rejects invalid input without changing the last result and writes into its
owned primitive arrays. `WireScratch.Propagate` is shared by the allocating
fixture and resident entry points; generated Java uses direct array access with no
`Ref` wrapper or Yog native service call in the kernel. Use `Level` to read
an individual level and `Snapshot` only when a detached copy is needed.

The native fixture again checks 28 snapshots / 259,729 levels in **both**
entry points; the resident workspace replaces topology only seven times.
Extra JVM checks mutate the caller's old graph/source arrays, reject bad
inputs, replace with smaller and empty graphs, verify independent ownership,
and compare 256 seeded successive source updates with the allocating entry
point. These checks run in the actual compiled Java backend output.

After the parity command, measure the paired JVM paths on the same host:

```sh
bash tools/script-parity/run-wire-resident-local.sh /tmp/vlsi-wire-evidence
```

This alternates the order of the two JVM variants, with a 2-second warmup
and three 2-second samples per variant and grid size, without running CI.
Hot-loop allocation is measured by `com.sun.management.ThreadMXBean`, not
estimated from array lengths. The allocating variant reads its resulting
array; the resident variant reads the same level from its owned state.
The benchmark does not include topology replacement or source array creation.

Local result, AMD EPYC 9V45 + Temurin 21.0.13.1+2, 2026-12-23 (medians):

| Active wires | Allocating µs | Resident µs | Allocating bytes/pass | Resident bytes/pass |
|---:|---:|---:|---:|---:|
| 112 | 0.933 | 0.686 | 1,520 | 0 |
| 1,888 | 14.252 | 13.192 | 22,832 | 0 |
| 30,464 | 147.617 | 97.125 | 365,744 | 0 |

The allocating path in this test shares the refactored scratch core; it is
not a replay of the preceding historical timing. The measured allocation
savings and speedup concern this JVM propagation pass only, not topology
edits, renderer, full VM state, GC pauses or Minecraft performance. There
is no measured SIMD claim. The generated source and raw CSV are retained
in the local evidence directory for this run.

## Sparse JVM topology candidate

`models/WireTopology.ys` builds the existing native directional wire topology
from a sorted sparse set of relevant cells. The input flags derive from
native `Cell::is_wire` and `is_solid`, not a duplicate block-kind catalog.
It ranks only active wires, checks board edges, climbs only an unobstructed
solid step, and descends only beside a non-solid cell. It never allocates a
`size³` world. The model owns cell ranks, offsets and directed links; only
the parity fixture packs wire IDs, offsets and links for comparison with
native snapshots. CSR construction runs on topology edits, never every tick.

After the resident parity run, generate and compare native topology:

```sh
bash tools/script-parity/run-wire-topology-local.sh /tmp/vlsi-wire-evidence
```

The native exporter uses the same initial 28 attenuation snapshots, plus
64 seeded sparse boards with solid, immovable, lamp, wire and air cells,
including upper boundary layers. The original attenuation fixture is
unchanged byte-for-byte. The Java runner compares every index, offset and
edge, then joins the first 28 graphs with the native-sampled source levels
and executes the resident JVM workspace. The 2026-12-23 local run returned
92 exact graphs (265,406 wire indices, 484,724 directed edges), and all
259,729 joined output levels matched native. SHA-256 of the native topology
fixture: `bdcd684c7b0a013d4cde2fe6118bef091e839a38672c80ae96aabf0945590301`.

Four additional interpreter/backend tests verify boundaries, non-wrapping
indices, slope and obstruction, a sparse high layer, and invalid inputs.
The topology builder is not yet a production VM; there are no per-tick
JNI calls in the candidate, but native cell-state sampling is still the
source for the joined fixture. The time to rebuild topology and the
component/solid power passes must be tested separately before switching.

## Electrical phases on JVM

`CellElectrical.ys` consumes the **test-only** packed native block fingerprint
and current cell state. It derives wire/solid classification, connection
mask and all six weak/strong outputs, then evaluates wire shape, solid
strong power, external wire source levels, solid weak power and the
`received(true)` input of each cell. The native fixture also supplies
neighbor and slope ranks; the candidate constructs the CSR in JVM and uses
the already-validated resident wire workspace between the pre/post phases.
The fingerprint is not a proposed public serialization or ABI. The native
world still owns cell/timer mutation at this stage.
The post-wire candidate now owns its solid-weak and received columns in
the board's `simulation/components/systems/PowerReception.ys` instance. The phase
oracle calls that concrete instance and checks each getter against the
unchanged packed native fixture; the packed fixture is not its internal
storage. Its extra ownership probe checks malformed input, independent
instances and clearing stale non-solid power. Full tick tests also
exercise topology replacement and independent boards. The previously
reported measurements below are historical baselines; rerun parity and
allocation/timing comparisons for this architecture change.

To regenerate and compare the fixture against the actual JVM compilation
(with the JDK/runtime variables used by the earlier commands):

```sh
bash tools/script-parity/run-electrical-jvm-local.sh /tmp/vlsi-electrical-evidence
```

The 2026-12-23 local run matched 2,576 native cell-state cases (all block
categories, six directions, varying power, port input and ALU face levels),
92 native snapshots with 582,406 active cells and 269,141 wire levels,
including 64 heterogeneous seeded boards. All classification, connection,
emissions, shape, initial levels, resulting wire levels and solid/received
outputs matched. The Java runner rebuilt topology 71 times and reused the
resident graph otherwise. Four independent interpreter/backend tests
cover directional semantics, a source-wire-solid chain, malformed array
lengths and generated Java without Yog native or `Ref` calls. Component
timers and reader scheduling are not yet migrated. This proof includes
no timing, allocation or SIMD claims for these additional phases.

The follow-up `BuildNeighborhood` pass derives every direct and slope
neighbor rank in JVM from the same sorted sparse cell coordinates, sharing
its coordinate boundary function with CSR construction. The native neighbor
arrays now serve only as an oracle, not as the inputs to the electrical
calculation. A side that is air inside the board still permits a diagonal
one-block slope; an out-of-board side does not. The benchmark/fixture runner
reuses geometry unless grid size or the sorted active-cell indices change.

The same 92 electrical snapshots were regenerated byte-for-byte; all
8,153,684 direct/slope ranks matched native, and all 269,141 wire levels
and the pre/post power phases still matched. Geometry was rebuilt 74 times
rather than every snapshot. A separate interpreter test covers diagonal
slope traversal through air, boundaries and invalid duplicate/out-of-range
indices. This establishes JVM-owned neighbor derivation, not yet ownership
of changing block/timer state or measured rebuild latency.

## Independent synchronous component ticks

`ComponentTick.ys` adds the reader outputs, torch inversion, repeater delay
and lock, comparator comparison/subtraction (no container input), and
observer pulse/32-bit observed fingerprint. The authored `src/simulation/services/RedstoneWorkspace.ys` initializes
its own state only once per circuit, applies explicit input-port changes,
then computes all subsequent steps from its own preceding state. The JVM
owns the geometry, cached wire graph, emissions, electrical passes and
component decisions; native snapshots are used only for comparison of
every code/power/strong/weak/timer/port/watched/points field after a tick.

`run-component-tick-local.sh` regenerates the native fixture and builds the
actual Yog Script Java backend output. On 2026-12-23, 17 independent circuits
and 432 sequential ticks matched all 556,416 state fields, including short
pulses, repeater locking, comparators, torch/solid interactions, observers,
port changes and 16 deterministic heterogeneous boards. Fixture SHA-256:
`5a1e3c98e29a1192c465ff522d2ca1e511830f1fc2d1edce08d38544872171d4`.

These are static-geometry circuits without inventory-backed comparators,
item movement, pistons, nested ALUs, cable/bus mutation or runtime events.
They establish synchronous state evolution for this subset, not an entire
VM or a game integration. The workspace is part of the actual mod source tree and the parity runner
compiles the seven files separately using the project-aware Java compiler.
The orchestration still allocates phase arrays. The native game route remains
active until the JVM workspace is integrated into the game runtime and the
remaining semantics are verified.

## Full static-tick timing checkpoint

After `run-component-tick-local.sh`, run the bounded local checkpoint:

```sh
bash tools/script-parity/run-full-tick-bench-local.sh /tmp/vlsi-tick-evidence
```

The fixture recreates the busy 16/64/256 layouts (wires, repeaters, solid
blocks, torches) and drives corresponding input ports through the same
periodic input sequence. The independent JVM implementation uses the same
preceding-state evolution. Before timing, 72 successive ticks of the three
circuits must match all 15,095,808 state fields. Parsing the fixture and
compilation are excluded; periodic input updates and the complete static
VM step are included. Both optimized native and JVM passes use 2-second
warmup and three 2-second samples, sequentially on the same host. Timing
includes JVM phase array allocations, measured by ThreadMXBean.

Local run on AMD EPYC 9V45, Rust 1.100.0 and Temurin 21.0.13.1+2,
2026-12-23 (medians, microseconds per tick):

| Edge | Active cells | Native Rust | JVM | JVM bytes/tick |
|---:|---:|---:|---:|---:|
| 16 | 288 | 15.560 | 13.892 | 16,672 |
| 64 | 4,608 | 264.940 | 197.240 | 265,696 |
| 256 | 73,728 | 4,034.747 | 4,025.855 | 4,250,720 |

This checkpoint includes only the implemented static-circuit semantics,
not inventory-backed comparators, movement, cable/bus mutation or nested
ALUs. At the largest size the median time is comparable, but the JVM phase
array allocation remains a concrete production issue. The next steps are
functional parity and a bounded resident-state pass, not repeated tuning
of a microbenchmark. No measured SIMD claim or Minecraft tick claim.

## Resident settle requests

`RedstoneWorkspace.Advance` accepts strictly increasing packed cell IDs
and levels as interleaved pairs. A complete frame is validated before any
port value changes. No change leaves an already quiet board quiet; a
changed input marks it dirty even when the settle budget is zero. Its
detached reply contains the number of steps, quiet flag and sorted
output/bidirectional port ID/level pairs. Geometry, wire ranks and the
settle comparison buffer belong to the instance. After a topology edit,
`Invalidate` fences every request until a successful `Initialize`; the
previous clock fact is restored with `ResumeClock` for a running board.
Only dirty/native topology snapshots initialize this path; the subsequent
native snapshots in the oracle are assertions, not input to the JVM.

Run the independent replay locally using the same JDK and API settings as
the other fixture runners:

```sh
bash tools/script-parity/run-resident-settle-local.sh /tmp/vlsi-resident-evidence
```

The runner compares output projections and complete cell states across
successive native batches with varying budgets and changed inputs, including
quiet zero-step batches, dirty zero-budget requests and reinitialization
after a topology edit. It also exercises invalid-frame atomicity, instance
isolation and explicit invalidation. It reports checked fields and input /
output word counts; these are correctness and transport-size evidence,
not timing or real JNI performance. The native runtime path remains active
until resident ownership can be attached to a real game board and measured.

Local run on 2026-12-23 with Rust 1.100.0, Loader source
`919f0c4355755b7192e4bbd08c241f448e090301` and OpenJDK
21.0.13.1 (Debian) on AMD EPYC 9V45: 5 topology initializations,
180 resident requests, 273 executed ticks, 54 quiet zero-step requests
and 25 dirty zero-budget requests. All 1,427,256 projected and snapshot
fields matched. Incremental requests carried 802 input words and 1,080
reply words, excluding initial topology snapshots. Fixture SHA-256:
`61aaad1782c79783c1c2a218eac12d9054c8e538c919753d5ee9b6d71cdd4957`.
The actual generated JVM code also passed the invalid-frame and ownership
checks. Existing 73 independent bounded batch and 432 synchronous-tick
oracles still matched, and the native project check and 80 regular
native tests passed (16 local-only tests ignored).

After the correctness runner, execute the matched bounded timing locally:

```sh
bash tools/script-parity/run-resident-settle-bench-local.sh /tmp/vlsi-resident-evidence
```

The first three scenarios each process the same 36 request frames, with
initialization/clone, fixture parsing and comparison outside the timed
request sequence. Both native and JVM include input updates, settling and
building the output projection; the JVM measurement excludes JNI and
records allocations during the request sequence. One 400 ms warmup and
three 400 ms samples, medians in microseconds per request:

| Edge | Active cells | Native Rust | JVM resident | JVM bytes/request |
|---:|---:|---:|---:|---:|
| 16 | 28 | 2.174 | 2.997 | 3,064 |
| 16 | 288 | 21.576 | 27.176 | 21,208 |
| 64 | 4,608 | 728.978 | 748.683 | 731,411 |

The resident path is close to native on the largest measured sequence but
still slower on these medians. These consecutive, mixed-budget requests
are not directly comparable to the prior isolated stateless 8-step
benchmark. JVM phase allocations remain significant on the largest
board. No gameplay or JNI speedup is established: runtime selection stays
native.

## Resident service lifecycle (not activated in game)

The internal typed provider exposes open, advance, snapshot and close
operations through the existing Yog service bus. It holds one explicitly
owned workspace per owner ID in the script provider generation. An existing
`ConcurrentDictionary<string, Shared<ResidentLease>>` publishes each lease
with atomic TryAdd. Each lease owns its own workspace lock; lookup never
waits on another owner's simulation and separate owners may run in parallel.
A lease is identified
by a fresh owner-issued token and the returned provider epoch. Advance and
snapshot require both. Close uses the token minted before open so an
owner can clean up even if the successful open acknowledgement is lost.
Closing an old lease cannot close a newer one. The terminal transition
under the lease lock elects exactly one remover; TryAdd cannot replace its
entry before removal. A previously retained handle checks the closed state
under the same lock, so it cannot change the new lease. A new script
classloader generation has a separate registry and epoch.

The test-only Rust owner uses the actual `call_export` request schemas,
but its local transport sends those same bytes to the real generated
Java provider records over a process pipe. The Java runner decodes and
encodes with `YogBus.fromBytes` and `YogBus.bytes`; it does not simulate JNI.
A child-first script classloader replacement exercises stale epochs and
handles, separately from actual Minecraft runtime reload.

The owner preserves a complete native VM checkpoint and a confirmed
input/budget journal. A checked snapshot compares full cell state and
clock/quiet facts to native replay before advancing the checkpoint. If a
remote advance may have executed but its reply is lost, the owner replays
the confirmed requests and applies the pending request once in Rust,
rather than retrying the remote mutation. Tests compare output projections,
complete native cell states and exact accumulated tick counts. Normal
owner drop closes the lease. No projected-only runtime path is enabled:
actual runtime owner disposal and provider unload, including a failed
close while a provider remains alive, must be proven before activation.

After generating the current scripts with the component-tick runner or
matching local Loader compiler, run the typed lifecycle proof:

```sh
bash tools/script-parity/run-resident-service-local.sh /tmp/vlsi-resident-evidence
```

The concurrency regression uses the actual generated lock, waits for an
alpha request or close to queue, and requires beta to finish before alpha
is released. It then verifies a queued old request cannot revive a closed
lease after reopening, and checks 64 eight-way opens and 128 eight-way
closes each have exactly one winner. The pipe tests cover local
request/reply serialization and lifecycle behavior; they do not measure
JNI or claim an in-game service integration.

The separate `ResidentConcurrencyBench.java` fixture uses actual generated
resident requests for 3- and 256-cell boards. Compile it into each variant's
class directory and run with JDK 21, ideally pinned to the same two CPUs.
Every measured sample verifies the final checkpoint against sequential
workspace execution. Setup and board construction are excluded.

## Analog cable runs inside the dynamic workspace

`run-inventory-local.sh` includes the 24 analog-cable boards alongside the
previous inventory and piston cases. Full ticks and batch checkpoints
compare actual packed cell IDs, all cell words, item slots and RNG against
the native VM. The analog fixtures cover multiple sources, a shared output
between disconnected runs, readers before publication, component decisions
after publication, isolated outputs, source-free runs and piston-driven
cable/port movement. The typed process and installed-selector lifecycle tests
also exercise the extended inventory frames. This does not enable nested
ALU/bus simulation or change the default native backend, nor does it
measure actual JNI or render Minecraft gameplay.

The native host now retains the same four contact columns and ascending
run order across ticks. Block placement/movement invalidates the immutable
plan; a VM clone shares it until either copy changes its layout. Sampling
all runs still precedes publication, including disconnected runs sharing an
output. Packed cell IDs remain u32 and the native level buffer is reused.
The JVM authored topology remains unchanged: selecting its shared
`CellRankColumn` / `AnalogCableRun` declarations as Rust-only removes them
from the JVM partition, so this host cache does not claim that migration is
complete.

The native regression compares the cached phase with the previous full
traversal across 384 changed-topology snapshots, including directional
ALU faces and shared output ordering. Local release measurements compare
the complete native analog phase after the cache is formed (not construction
or full VM/game FPS): 224 cables, 9279.2 → 649.9 ns; 3968 cables,
156808.3 → 5210.6 ns, with exact levels after every alternating batch. The independent compiled JVM inventory harness additionally matched 128 boards/713900 mover-phase fields, 136 boards/4896 full ticks (864 cable ticks, 42 cable and 74 analog port moves)/2263334 fields, and 72 boards/2592 batch checkpoints/1314772 fields.

## Wire-only nested ALUs and digital bus channels

Run `bash tools/script-parity/run-nested-wire-local.sh /tmp/vlsi-nested-wire`
with the same verified loader JAR and local JDK. The real Rust VM exports
the initial board, grouped ALU wires, input changes, all cell words, every
queried channel level and the native pending ALU set. Generated JVM scripts
are compared after each complete tick, including high u16 channels,
duplicate sinks, competing sources, disconnected runs, feedback and
analog ALU faces. This is the direct, fixed-geometry route with no nested
child chips or resident serialization. Existing static/motion/inventory
routes reject these boards and continue running unchanged.

## Nested child leaf circuits

`bash tools/script-parity/run-nested-child-local.sh /tmp/vlsi-nested-child`
compares the real native VM-mode parent and independently stepped child
VMs to compiled JVM. It checks every parent cell field, channel and
pending/unstable bit, child VM cell words, quiet/clock facts, remaining
per-server-tick budget and settled-on input snapshot. Multiple sibling
inputs are sampled before any child executes; outputs become visible
after the whole sibling phase. The importer accepts fresh fixed-geometry
static leaves, not arbitrary recursive checkpoints or native lookup tables.
The production selector and service guards still exclude nested ALUs.

## Recursive fixed-geometry nested settle

`bash tools/script-parity/run-nested-recursive-local.sh /tmp/vlsi-recursive`
checks native settle budgets versus the compiled recursive JVM route,
including truly executed three-level boards that become quiet and wake
again after input changes. The diagnostics recursively compare all
queried channel levels, pending/unstable, child budgets, settled-on
inputs, clock/quiet and every cell word. The nested initialization tree
is validated separately from runtime state and is not a restore format.
The resident protocol and default native backend are unchanged.

The recursive settle fixture also exercises the internal fixed-topology checkpoint:
a freshly initialized workspace resumes from the live tree every seven batches,
then continues against the original native oracle. Truncated, trailing, corrupt
and mismatched-route frames must leave the live checkpoint unchanged.

`run-nested-recursive-local.sh` now also runs the typed generated JVM
resident transport regression: 60 leases, 3600 native projections,
240 provider generation replacements and 180 lost replies. A new
lease restores the last confirmed checkpoint; stale owners and wrong
modes are rejected without mutating state. The installed-chip backend stays gated to explicit opt-in and its verified domain.

The nested runner also exercises the real installed-chip selector and
shared resident owner, including production native definition capture,
sparse per-route proof (individual bus drives as well as channel levels),
journal reconciliation, keyed non-tabulable child VMs, lookup-table
exclusion, lost reply, provider replacement, and corrupted proof.

## ALU graph camera

The production camera in `src/alu/models/` is compiled to native Rust.
The JVM oracle uses the same authored camera files with the source SDK
pinned by the native tests; no old registry compiler is needed.
Run it without launching Minecraft:

```sh
YOG_LOADER_SOURCE=/path/to/Yog-Mod-Loader \
  YOG_JAVA_API_JAR=/path/to/yog-java-api.jar \
  JAVA_HOME=/path/to/jdk21 tools/script-parity/run-alu-camera-local.sh
```

The same deterministic 65,536 inputs are exercised by the native
`generated_camera_preserves_binary32_operations_and_limits` test. The runner
also compiles the authored column layout and position index: all 256
maximum-depth schedules, 128 nullable feeds, 262,144 placements, and
all 256 live position slots (including value detachment and NaN payloads).
The local ignored `pointer_snapshot_benchmark` isolates the previous
snapshot-copy shape against the actual borrowed Move handler. Use
`render_boards` and `tools/docs/render_board.py` for recorded canvas
previews; `LANG_YRES=resources/Strings.ru_ru.yres` selects the real binary
translation catalog. These previews do not launch the client.

## Editor skin grid

The authored skin plan in `src/editor/models/` selects the native target;
`EditorWorld.PaintSkin` streams ordered writes through the standard world SDK. Compare the
same authored models on the JVM before running Minecraft:

```sh
work=$(mktemp -d)
cargo run --locked --manifest-path tools/script-parity/Cargo.toml \
  --example emit_editor_skin_grid > "$work/EditorSkinGridScript.java"
"$JAVA_HOME/bin/javac" --release 17 -cp "$YOG_JAVA_API_JAR" \
  -d "$work/classes" "$work/EditorSkinGridScript.java" tools/script-parity/editor-skin-grid/EditorSkinGridProbe.java
"$JAVA_HOME/bin/java" -cp "$work/classes:$YOG_JAVA_API_JAR" EditorSkinGridProbe
```

The JVM oracle compares 3,075,845 ordered writes. The native
`skin_world_write_order_matches_historical_every_tier_and_axis` and
`partial_face_without_a_grid_coordinate_has_no_lanterns` tests exercise
the geometry plan against the historical scan using a recording target.
The ignored `skin_grid_benchmark` uses an identical checksum target on both
paths to exclude world I/O. The `redstone-port` native probe additionally
executes the actual generated `PaintSkin` method, comparing material, position,
order and encoded SDK frames with the historical world calls; rejected and
malformed replies do not interrupt the remaining best-effort writes.

### Inventory import domains

The storage model validates dictionary bounds and every packed slot before
publishing a replacement. The direct native mover snapshot deliberately
retains historical overfull slots (up to the native u8 quantity limit);
the electrical workspace uses the explicit strict import and rejects
quantities greater than the item's stack capacity. An empty slot may retain
its old item ID in both domains. The import contract checks detached arrays,
late invalid slots, unchanged old state and clock, and a successful mode
switch; the same inventory parity command runs the standalone
`InventoryImportContract` against generated JVM classes.

## ALU graph depths

The same authored `GraphFlowDepths.ys` runs in the production Rust
layout and can be verified on JVM with the published backend:

```sh
work=$(mktemp -d)
cargo run --locked --manifest-path tools/script-parity/Cargo.toml \
  --example emit_graph_flow_depths > "$work/GraphFlowDepthsScript.java"
"$JAVA_HOME/bin/javac" --release 17 -cp "$YOG_JAVA_API_JAR" \
  -d "$work/classes" "$work/GraphFlowDepthsScript.java" tools/script-parity/alu-flow/GraphFlowDepthsProbe.java
"$JAVA_HOME/bin/java" -cp "$work/classes:$YOG_JAVA_API_JAR" GraphFlowDepthsProbe
```

The JVM and production Rust oracles cover 288 graphs and 73,728 slot
depths, plus maxima, missing slots, cycles and repeated calculations.
The ignored native `graph_depth_layout_benchmark` measures two old
calculations, one old calculation and one generated model through the
actual BoardView adapter. Run locally in Release; it does not start
Minecraft or measure FPS.

## ALU ordered wire membership

`GraphWireIndex.ys` owns the incoming/outgoing slot ranges used in the
real three-sweep ALU layout. Each range preserves wire order; panel/bus
endpoints are not indexed as chips. The host chooses direct traversal
when the chip/wire pair count does not amortize the slot-domain index.
The per-chip mean no longer builds temporary vectors.

```sh
work=$(mktemp -d)
cargo run --locked --manifest-path tools/script-parity/Cargo.toml \
  --example emit_graph_wire_index > "$work/GraphWireIndexScript.java"
"$JAVA_HOME/bin/javac" --release 17 -cp "$YOG_JAVA_API_JAR" \
  -d "$work/classes" "$work/GraphWireIndexScript.java" tools/script-parity/alu-flow/GraphWireIndexProbe.java
"$JAVA_HOME/bin/java" -cp "$work/classes:$YOG_JAVA_API_JAR" GraphWireIndexProbe
```

The JVM probe checks 13 builds, 7,239 ordered ranks and 6,656 range
boundaries. Native tests verify both directions over real BoardView wires.
The local ignored `graph_wire_index_benchmark` includes constructing the
index and traversing both directions three times, compared with direct
scanning without the old mean allocations. On two pinned cores of AMD
EPYC 9V45, Rust 1.100 Release, median of 18 alternating samples:
at 16 chips / 64 wires 1.77–1.79 µs versus 0.64–0.65 µs;
64 / 256: 34.9–36.3 µs versus 1.90–2.02 µs;
256 / 1024: 678.6–679.0 µs versus 7.51–7.62 µs.
At 1 and 4 chips the scan-only baseline is faster by roughly 14 and
96–105 ns, respectively; small graphs use the direct traversal branch.
This is a membership microbenchmark, not the entire layout or FPS.
The three existing canvas recordings were byte-identical to the
previous native layout (9,065 operations).

## Nested scalar settle allocations

`RedstoneWorkspace.SettleFixedSteps` returns the consumed step count (or
-1 on refusal); the existing workspace owns its quiet flag. A nested
chip's input sampling, execution and budget commit remain separate.
The child no longer builds a two-word result array, and resident advance
builds only the final reply rather than a status array and a reply.
Existing JVM/native wire-format entry points still return the same
detached arrays. `FixedSettleContract` checks negative budgets, zero
steps, quiet/clock state, invalidation and refusal of dynamic workspaces.

Run the recursive fixture oracle first, then the local replay benchmark:

```sh
tools/script-parity/run-nested-recursive-local.sh "$work"
tools/script-parity/run-nested-settle-allocation-local.sh "$work"
```

The benchmark compiles on JDK 21, replays all 60 boards / 3,600 batches,
warms 30 replays and measures seven samples of five replays each. Board
initialization and fixture parsing are outside the measured region. Its
CSV columns are sample, wall ns/batch, caller CPU ns/batch, allocated
bytes/batch, batches and checksum. It does not launch Minecraft.

On local AMD EPYC 9V45 / Azul JDK 21, pinned CPU 3 and 4 (two alternating
processes per revision and core; median of the final five samples per
process), actual caller allocation fell from 48.253 to 6.488 / 9.358
bytes per batch after JIT warmup. Caller CPU time was 4.568→4.756 µs
and 4.811→4.572 µs respectively; wall timings varied substantially,
so these results demonstrate lower allocation, not a sustained speedup.
The static, piston, inventory batch and recursive native/JVM fixtures
matched 4,244,558 fields in both revisions, including 540 fresh restores,
1,620 rejected corrupt frames and 144 rejected topology changes.

## Item tooltips (local SDK candidate)

The native codec is still responsible for reading existing compressed and
uncompressed NBT; typed export records carry the metadata without formatting.
The authored Yog Script registers item text providers and formats the same
resource keys. No native tooltip registration remains.

Use a source-built Loader compiler and matching real Java API jar supporting
`[Import]` records and `Res.Strings` access (Loader master e989a75 or later):

```sh
python3 tools/script-parity/run-tooltip-local.py /tmp/vlsi-tooltip-evidence \
  --yog /path/to/source-built/yog --api /path/to/yog-java-api.jar
```

With JDK 21 and Rust 1.100.0 this captures 21 actual native export
replies, compiles all of the mod's generated Java, and compares 72 tooltip
lines across the six tiers and three actual resource locales. Translation
lookup is supplied by the test from the existing resource files; there is
no Minecraft, JNI bridge, graphical rendering or live-game claim.

## Native lifecycle ordering (local SDK candidate)

`src/infrastructure/lifecycle/Lifecycle.ys` is a Rust-targeted authored Script unit. The existing
Rust event subscriptions pass their component methods directly as
`Action` parameters; the native compiler monomorphizes these callbacks,
with no bus/JNI or boxed handler. Event registration remains the Rust
host's responsibility until the native registry API migrates.

With Loader source 52a8705 or later, run `yog check` and
`cargo test --manifest-path obj/Cargo.toml --locked --lib native_script_preserves_server_lifecycle_order`.
The actual generated Tick, Started and Saving functions are checked
against the original ordered phase lists. This is native source parity,
not a Minecraft launch or a claim about full-game tick performance.

## Native editor NBT snapshot boundary (local SDK candidate)

`EditorEntityData.ys` reads and writes entity NBT through the native SDK;
`SnbtTopValue.ys` owns the UTF-8 top-level key/value traversal and skips
nested values and escaped strings. The Rust host retains the existing
Unicode key comparison, SNBT replacement formatting and persisted schema.
The old production scanner is removed; its implementation exists only as a
differential-test oracle. No generated sources are hand-edited.

Use a source-built Loader compiler at ff25fba or later, then run:

```sh
yog check
cargo test --locked --manifest-path obj/Cargo.toml --lib native_snbt_top_value_matches_previous_scanner
cargo test --locked --release --manifest-path obj/Cargo.toml --lib native_snbt_top_value_matches_previous_scanner
python3 tests/run-native-probe.py --sdk /path/to/Yog-Mod-Loader --probe redstone-port
```

With Loader source 91c63b2 or later, `EditorEntityData.ys` also resolves
player UUIDs from the actual SDK `PlayerInfo` record. Inventory capture calls
Info then Nbt in Yog Script; inventory restore moves the UUID out of the
owned reply before reading and replacing the existing inventory data. The
separate historical gamemode lookup remains in Rust. The packed probe
checks exact call counts/order and disconnected or unavailable branches.


## Native digital bus read (local SDK candidate)

The authored `CableNetworkService.ReadLevel` calls `YogPipes.Level` using
the automatically generated `PipePos` from the resolved dependency. The display
constructs one address per tick and lends it via `in PipePos` to the cable
service for each read and acknowledgement. The existing Rust board-facing
`ReadBusLevel` entry retains its BlockPos ABI and delegates to the same policy.
There is no authored duplicate wire record or import declaration. The optional
import keeps unavailable or failed providers distinct from a business Result.Err
until the caller applies the original zero fallback.

With the Loader source supporting shared generated import records and readonly record loans:

```sh
export YOG_API_PATH="/path/to/Yog-Mod-Loader/rust/crates/yog-api"
yog check
python3 tests/run-native-probe.py --sdk /path/to/Yog-Mod-Loader --probe pipe-import
```

The same native SDK is shared by the generated unit, VLSI and the published
Rust Pipes 0.15.0 client. The real wire parity probe checks 28 cases in both
profiles without starting Minecraft. Physical network behavior still needs
in-game validation with a compatible released Loader.

## Native digital bus write (local SDK candidate)

`CableNetworkService.WriteLevel` calls `RedstonePortService.SignalLevel` directly
across selected stateless Yog Script files, preserving the public generated
`ys_SignalLevel` symbol. Loader source c6f62f4 or later resolves this native
cross-module call without a handwritten wrapper. The generated optional YogPipes.Emit import uses the original Rust Pipes API; a terminal ErrorOrNull return
moves the owned native error rather than copying it. The original missing
provider text and caller's native warning are preserved. Both legacy Rust
bus-drive wrappers are removed; the board still computes the same adjacent
position and the display uses its exact original position.

The wire probe checks all 256 intensities, four channels, eight provider
outcomes and exact emitted byte frames against published Rust Pipes 0.15.0.
The new strict unit decoder rejects a malformed boolean success which the
legacy generic exported Rust client accepted; valid unit success and all
other business/transport outcomes match. This explicitly does not claim
physical Minecraft behavior or publication against an older Loader.

The editor's placement and removal passes now call authored
`CableNetworkService.ys` for exactly the analog cable, digital cable and Redstone
Port IDs. No additional queries for unrelated blocks. Native Rust only
displays the returned warning; original published Pipes export remains intact.
The native pipe-import probe covers eligible, unrelated, lookalike block IDs and
provider failure cases against the published Rust client.

Board analog side reads and writes live in `CableNetworkService.ys`, using
the existing `CableFaceOffset` and the same network read/write operations. The two former
Rust side methods are removed. A missing or digital cached connection
performs no provider call; the board still sees zero for unavailable analog
input. Rust retains only the original warning boundary.

Center-and-neighbor refresh is now the authored `CableNetworkService.RefreshAround`
operation used by board, display and first-seen port paths. It preserves
best-effort refresh errors and the original face order; no Rust refresh loop
remains. The native redstone probe exercises all 64 neighbor patterns and
five provider outcomes through the real published Rust client.


Redstone Port tick input, old-channel reset and output now execute authored
`RedstonePortIo.ys` provider operations. The input passes raw world power
without the ALU-specific clamp; the output reads Pipes only when configured
as output and preserves the historical zero fallback. The prior Rust
`emit`, `level` and `refresh` calls have all been removed from the mod
source. Remaining Rust Pipes operations are registration and network-info.

`run-display-frame-stamp-local.sh` compiles the authored frame stamp, surface
and playback against the source SDK on JVM 21. The oracle checks 800,000
unsigned frame-identity combinations and 2,016 playback steps, including the
33 ms redraw boundary, refresh without restarting animation, expiry, full
u64 frame age and the exact aspect of the drawn surface.
