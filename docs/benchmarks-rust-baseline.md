# Rust VM baseline (host only)

Measured locally on 2026-12-23, before any migration to Yog Script. This is
not a Minecraft tick benchmark and does not include JVM or native service
bridge time. The same fixture and machine must be used for future pairs.

- Source: `882b98e1ad8a2e1f0be271a3a3d64497ce0b2619`; simulation tree
  `d76fe34198e79be4c4fdf8e5e93682fb7731aa09`, benchmarks tree
  `3d4b22d05f7fafbc07bd5128ac56c43acdaa847f` (both unchanged from the
  pre-migration Rust implementation).
- AMD EPYC 9V45 96-Core Processor; container exposes 9 logical CPUs;
  Linux x86_64; Rust 1.100.0 (0ef1bc386), Yog CLI 0.60.0, Criterion 0.8.2.
  CPU topology is not visible through the container's sysfs.
- Cargo lock SHA-256: `3781c80ba93c0e94344e991c88a16f2340c012d1ebf3934ea9818db5b1aabf21`.
- Warmup 0.5 s, measurement target 3 s, 20 samples for `vm_step`,
  10 for `vm_load`. Median and 95% confidence interval from Criterion's
  `estimates.json`, all values in microseconds.

| Edge size | VM step median (95% CI) | VM load median (95% CI) |
|---:|---:|---:|
| 16 | 17.59 (17.12–17.75) | 15.04 (14.58–16.94) |
| 32 | 66.68 (65.28–68.21) | 77.02 (74.50–86.77) |
| 64 | 270.29 (263.73–274.48) | 417.22 (410.81–431.16) |
| 128 | 1,226.21 (1,103.61–1,323.17) | 2,480.43 (2,417.44–2,521.13) |
| 256 | 4,517.27 (4,429.16–4,703.05) | 23,750.84 (23,273.00–24,668.14) |

Group-level peak RSS (all five sizes): step 12,028 KiB, load 9,444 KiB.
These are whole-process high-water marks, not allocated bytes per tick.

`yog check`, 79 native unit tests (3 explicitly ignored), 10 Criterion
smoke cases, both timing processes and the source tree integrity check
all succeeded. Raw logs and measurements are produced locally by
`bash tools/bench/host-baseline.sh` in `benchmark-evidence/`.
