# Fabrication material parity probe

Build Yog VLSI and this test mod with the same Yog Loader SDK and `yog` CLI.
Run `yog build debug` from each mod's directory. Keep the two resulting
packages and Yog Pipes in `yog-mods/` on an isolated Forge 1.20.1 server
with Yog Loader installed. Do not install the probe in a production world.

The probe runs once at server start. Look for:

```text
VLSI parity PASS: 8192 live Rust-to-Script fabricator calls
VLSI quote PASS: 4096 live Rust-to-Script nested quotes
```

This checks the actual mod's provider, JNI bus and signed wire representation
against Rust's unsigned saturating subtraction and ordered nested-chip
discounts, including fractional recipes and round-once behavior. It does not need a player
and does not touch inventory or world blocks. A missing provider is a failure:
Rust's fallback in the workbench cannot mask a broken script in this check.

## Benchmark mode

Start the same isolated, loopback-only server with the environment variable
set before launching Java (for example, on Linux, `YOG_QUOTE_BENCH=1 bash run.sh nogui`).
Keep the VLSI package and JVM fixed. Restart the server with the probe built
by `yog build debug`, then repeat with the probe built by `yog build release`.
Never load both probe packages at once.

For 1, 16 and 128 rows, each path receives the same prebuilt arguments:

- `rust_ns`: direct Rust calculation, without the loader bus.
- `native_bus_ns`: the same Rust function through a native export on the bus.
- `script_bus_ns`: the VLSI Yog Script export including SDAT marshalling and JNI.

Each result is a median of seven timed rounds after three warm-ups. The probe
rotates the order of paths, verifies each input and compares the checksums in
every measured round. Wait for `VLSI-BENCH COMPLETE` and stop the server normally.
Rows are microbenchmarks, not measurements of gameplay, tick throughput or
startup time. Compare debug and release separately; a warmed JVM with a
debug Rust caller is not evidence that the full stack is in a debug profile.
