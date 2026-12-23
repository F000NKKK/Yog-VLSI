# Live Forge raster parity probe

An isolated **test mod**, not part of VLSI's production package. Run
`bash tests/forge-raster-probe/prepare.sh` from the VLSI checkout with the
pinned Rust toolchain. This generates the provider from the exact shared
Script fixture and embeds deterministic command batches (64, 256, 1024).
From `tests/forge-raster-probe`, with the Yog CLI 0.60.0, beta.7 SDK and a
Java 17-compatible API jar, run `YOG_TARGETS=linux-x86_64 yog build release`.
Install only `bin/vlsi-raster-parity.yog` and the official matching Yog
Loader into a new loopback-only Forge 1.20.1 (47.3.0) dedicated test server.
Use Java 17 and a separate test world, never a user's production world.

At server start the probe calculates the full RGBA image with actual Rust
`gpu::render`, calls its script provider through the real loader service
bus and byte-compares every pixel. A missing provider is an explicit
failure; there is no native fallback. Then it rotates native and bus
measurements, three 200ms warmups and seven 200ms samples each; prints median
ns/frame and `VLSI RASTER COMPLETE`. Stop the server normally afterward.
Do not treat these microbenchmarks as gameplay or general tick throughput.
The test uses the same candidate kernel and actual VLSI Rust GPU module,
not the full VLSI mod or a Minecraft client renderer.
