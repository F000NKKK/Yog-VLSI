# VLSI Script parity harness

Run locally from the repository root with Rust 1.100.0:

```sh
cargo test --manifest-path tools/script-parity/Cargo.toml --locked --release
```

This isolated development-only crate uses the published interpreter and
analyzer from the Yog CLI 0.60.0 toolchain. It imports the **actual** native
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

## Wire attenuation candidate

`fixtures/WirePropagation.ys` isolates the strongest-first wire attenuation
pass of `src/vm/wire.rs`. The graph is compressed sparse-row adjacency over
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
