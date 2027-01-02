# Native redstone port boundary parity

Generate the actual VLSI native unit with a source-built SDK that supports
native World service calls, lexical nullable strings and checked Rust export imports. Use the same source API for the whole generated crate:

```sh
export YOG_API_PATH="/path/to/Yog-Mod-Loader/rust/crates/yog-api"
yog check
python3 tests/run-native-probe.py --sdk /path/to/Yog-Mod-Loader --probe redstone-port
```

The standalone process supplies a test host through the published Yog ABI.
It compares real generated Yog Script calls against the previous native
redstone API and the published Pipes 0.15.0 Rust client for both port
directions, zero and nonzero (including high-byte) signal levels, channel
reset, and present, absent, malformed or failed host replies. The exact
ordered SDK call payloads must match, including zero provider calls for
inactive output ports. The output no longer uses a Rust callback. The additional state-query cases compare the historical port prefix
and exact pre-property cable ID, including empty/Unicode state, absent or
malformed replies, reversed choices and duplicate choices. Each query uses
one actual SDK frame; no game object is simulated. It does not launch Minecraft, test physical block behavior, or
claim a full Pipes network simulation.

The routing extension also compares every persisted u16 channel, every
byte intensity, and all six canonical plus five invalid face names against
the historical mapping. Pure routing issues no SDK calls; the actual mod
tests additionally verify positions over signed Minecraft coordinates.

With Loader source ff25fba or later, the same executable also checks 30
entity NBT read/write cases: present, empty, absent, malformed and unavailable
reply frames, Unicode and nested SNBT text. Each migrated call matches the
old native call payload, outcome, and exactly-one-call behavior. Run it in
both debug and release profiles. The SNBT scanner itself is checked in the
mod's `native_snbt_top_value_matches_previous_scanner` test (13,902 exact
historical spans, nested values, duplicate keys, Unicode whitespace and
malformed inputs). No player or world state is changed by these probes.

With Loader source 91c63b2 or later, the editor player snapshot probe also
checks 18 UUID/snapshot cases. The native generated code reads Player.Info
once, moves the UUID string when needed, and preserves the exact original
Info→Nbt order. Missing, malformed or unavailable Player.Info results do not
query NBT; a valid UUID with an unavailable entity still makes the same
second query. The test host provides real packed PlayerInfo and Nbt replies,
including Unicode. No Minecraft connection is made.

The next native compiler extension also returns a checked Atom projection
as owned text. The same probe covers nine additional game mode reads,
including all four vanilla modes, Unicode, missing, malformed and
unavailable replies. Each call retains the existing exactly-once SDK
request and null behavior; the editor's survival fallback is unchanged.

Refresh-around parity exercises all 64 neighbor masks across five provider
outcomes. The actual generated YS visits the center first, queries all six
face neighbors in the historical order, and refreshes only exact cable IDs.
The published Rust Pipes client and actual SDK block-state request are the
oracle; compare full refresh frames, positions and ordering. Both profiles.


On the beta.15 candidate SDK, 240 direction/capability/channel/outcome
triples exercise 720 operations: raw input emission, channel reset, and
lazy output reading/writing. The test deliberately includes raw 255 to
guard against introducing the independent ALU nibble clamp. Both Debug
and Release use the exact same source API as published Rust Pipes.

RedstonePortService: actual generated input ticks revalidate first-seen links
before signal emission; output ticks select the persisted channel and remain
lazy for input ports. Configuration uses the real non-escaping host callback
to replace persisted state between clearing world output and the old link.
The probe compares 462 service ticks and 176 configuration changes to the
historical Rust frames, including invalid persisted channels and failed
providers. The source requires checked native stateless void call statements.

Named-port discovery walks the six analog-only neighbours and queries the
typed Pipes network metadata from Yog Script. The native host callback
receives only present network IDs, not positions or a compound record.
The probe compares all 64 mixed analog/digital masks across seven network
outcomes, exact ordered state and metadata frames, and full unsigned network
identities including zero and u64::MAX (448 cases). The previous Rust Pipes
client remains exclusively the oracle for this behavior. Requires the source
SDK with verified project imports and linked nullable scalar returns.

DisplayBusService: 280 cases compare the exact SDK frames with the
superseded Rust controller. One generated PipePos is constructed each tick
and its readonly reference is passed between the display and cable services;
the Rust board-facing API remains unchanged. The persisted first channel is clamped across
its entire boundary range; each data/register byte is read least-significant
bit first, only when TOGGLE changes. A real native callback receives the
register, data and new TOGGLE before ACK is emitted. Provider business
errors, unavailable transport, malformed replies, Unicode and nonzero
high-byte levels retain their previous behavior.

Display placement denial/refund: 54 cases compare 192 exact SDK frames
against the previous Rust effects. All player modes, unknown or missing
player data, and missing/malformed world replies preserve the order of
anchor clearing, player lookup, item return and actionbar notification.

Display audience: 1027 scenarios compare the old Rust online-player and
entity lookup with the authored YS visitor, including duplicate viewers,
Unicode, order, empty and unavailable lists, failed player and entity replies.
The probe compares 10,249 ordered SDK/callback records in each build profile.

With Loader source a0b125c or later, the display audience probe also
compares the removal broadcast with the original Rust networking loop.
Thirty scenarios cover empty/unavailable lists, repeated and Unicode
recipients, original raw byte payloads (including all 256 byte values),
and failed or malformed provider replies. The expected 114 ordered frames
include the initial online-list request and every recipient send; a failed
recipient does not terminate the broadcast.

Editor restoration: 91 support IDs and 240 schedules (24,544 ordered SDK
frames and callbacks in Debug), including duplicated positions, reversed
blueprints, missing/malformed/refused state writes and all five topology
reply outcomes. The historical stable partition is the reference.

Editor capture: 144 sparse snapshots, 444 exact ordered scan/capture
records; the generated loop lends state text and passes world/relative
BlockPos values without an intermediate collection.
