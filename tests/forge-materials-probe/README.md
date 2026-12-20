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
