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
