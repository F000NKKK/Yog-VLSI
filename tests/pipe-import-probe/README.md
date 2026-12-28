# Digital bus read migration: Yog Script ↔ Rust Pipes

With Loader source 2f80c78 or later, generate VLSI against the source SDK
(same exact API instance for the main mod, generated script crate and Pipes
client). If a stale generated obj/Cargo.lock retains a second older API,
update that local lock to the SDK version; never publish an untested split SDK.

    export YOG_API_PATH="/path/to/Yog-Mod-Loader/rust/crates/yog-api"
    yog check
    python3 tests/run-native-probe.py --sdk /path/to/Yog-Mod-Loader --probe pipe-import

The probe uses the published yog_pipes_exports 0.15.0 crate and actual
generated VLSI method, not a handwritten substitute. It compares exact packed
request bytes and one call for each of 28 cases: Unicode dimension, signed
coordinates, channel boundaries, successful byte/zero, business Err, missing
or failed provider and malformed frame. Before host registration the method
also returns zero without interned addresses. The test host provides
deterministic replies through the real ABI; this is **not** a Minecraft run
or a physical Pipes network test.

The write extension compares 8,192 additional native emit calls against
the published Rust client. It exercises every byte input intensity, four
channel boundaries and eight provider outcomes, including the empty
business error, Unicode, missing/failed transport and a malformed unit
reply. Both implementations clamp to 15 and the complete framed request
and returned error are compared. The legacy generic client accepts a bool
in place of a unit success; the typed optional import correctly rejects all
1,024 malformed-unit replies while preserving every valid and other failed
wire outcome. Before registration the writer returns
the original unavailable-provider message without interning an address.
The actual mod moves write/clamp to authored Yog Script, retaining the
existing Rust warning at each caller until native logging is supported.

Editor cable refresh uses the same published Rust Pipes ABI. Test both profiles:
56 cases, including exact one-frame responses for 24 eligible block/outcome
pairs and zero calls for 32 unrelated IDs. Malformed unit replies are rejected
strictly, as for bus writes. No Minecraft runtime is involved.

Analog board face I/O: 98 reads and 28,672 writes per profile. The published
Rust client serves as the original oracle, including each face, unknown face
fallback, cached disabled connection, nonzero/zero level, all 256 outgoing
levels, business/transport failures and exact packed frames. The stricter
malformed-unit behavior remains intentional.

Editor cleanup: the generated `RemoveEditorBlock` writes air through the world
service before revalidating the old cable or endpoint. All 25 block/outcome
pairs check the real ordered native frames (including unrelated blocks that
must not refresh). Both room preparation and removal use the same path;
programmatic world edits do not emit Pipes' player-place/break events.
