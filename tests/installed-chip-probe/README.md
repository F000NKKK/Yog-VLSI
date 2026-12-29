# Installed chip backend smoke

The ordinary production selector is exercised in
`native::board::chip_simulation::tests::installed_script_backend` over the real
generated Java provider records, using the existing local resident
runner. The user-facing default remains native.

For a real Minecraft integration smoke, the source hook in this directory
is injected **only** into a new disposable VLSI source copy. It constructs
the actual root `Installed` from a native CircuitData, then exercises
the exact same adapter as the board tick. The hook is not part of the
shipping source and does not create physical blocks or install items in a
player's world.

```sh
tests/installed-chip-probe/prepare-copy.sh /tmp/vlsi-installed-probe
cd /tmp/vlsi-installed-probe
YOG_TARGETS=linux-x86_64 yog build debug --dev
```

With the same pinned Java API, Fabric 1.19.2, Pipes and separate
fabric-resident-probe described in `../fabric-resident-probe/README.md`,
put the disposable copy's package in the marked loopback-only server.
Run the existing startup runner twice (restore plain server.properties
between runs):

- Default, with `YOG_VLSI_SCRIPT_SIMULATION` unset: require
  `VLSI-INSTALLED NATIVE PASS`.
- Explicit `YOG_VLSI_SCRIPT_SIMULATION=1`: require
  `VLSI-INSTALLED SCRIPT PASS`.

In addition to the runner exit status, inspect both logs for these
markers and reject any `VLSI-INSTALLED FAIL`.

Verified locally on unmodified public Loader 0.7.0-beta.8 Fabric 1.19.2,
exact source compiler, JDK 21, Rust 1.100. The disposable copy's
artifacts (not release files):

| Package | SHA256 |
| --- | --- |
| Test-copy VLSI | `15c2f920e0a90d3bc79b65d6eadee0293530755a2067c956ade06fd3f1143f38` |
| Pipes | `b1b2f89727d35a96fc4e93d522fcee804bce79c9531291ccbe9bb97b2c3824b1` |
| Resident probe | `1fe34b38d610741c2a798573e6d3bf688a4c4d53d8e570983ba3a8a7be16ae78` |
| Official Loader | `3a2aa48e11f780640b1cd1711e05d09ab8fc0f560c5e44050d62ea81a6cb5ef3` |

Both runs exited 0 with all dimensions saved. Actual markers:

```text
VLSI-INSTALLED NATIVE PASS: actual Installed constructor, default native route
VLSI-INSTALLED SCRIPT PASS: actual Installed constructor, JNI, 24 native comparisons
```

The latter verified a live lease throughout the 24 comparisons and
explicitly reconciled the final checkpoint. This is not a timing claim,
physical player interaction or automatic default activation.

The same disposable hook additionally creates a real keyed, non-tabulable
nested circuit using `CircuitData::vm_with` and the real Installed
constructor. Require both the existing inventory marker and
`VLSI-NESTED NATIVE PASS` or `VLSI-NESTED SCRIPT PASS` respectively.
The nested fixture uses an observer leaf (no lookup table) and compares
60 batches with the independent native VM, including explicit server tick
resets and zero budgets, then verifies the resident native anchor.

Verified again on the same official Fabric beta.8/JDK21/Rust1.100 setup:
both real keyed Installed nested modes passed the 60 comparisons,
the existing 24-comparison inventory/default probe passed, and both
servers exited 0 with all dimensions saved. Exact disposable artifacts:

| Package | SHA256 |
| --- | --- |
| Test-copy VLSI | `f49af945ed79fb7c7d1840de4624703b3282d7044d395971277ed4646587e1ba` |
| Pipes | `b3de6938e631f9934a9355c53ad0f9121672694de24669fb60e0f6525bdb8d80` |
| Resident probe | `dec3be7cc7f322aaf9fdce222cca3417f8c96407ac8c3f60ca79c59375dff17e` |
| Official Loader | `3a2aa48e11f780640b1cd1711e05d09ab8fc0f560c5e44050d62ea81a6cb5ef3` |

No player interaction, CI benchmark or release was performed.

Optional local benchmark: set `VLSI_NESTED_BENCH=1` on the same
throwaway server. The hook alternates native/Script installed selectors
for 1, 16 and 64 independent keyed ALUs; 64 warmups and 512 samples
each. It requires equal steps and outputs, a live Script lease, and
a final verified checkpoint. The logged p50/p95/mean include the
actual JNI and reconciliation costs, not just VM computation.
