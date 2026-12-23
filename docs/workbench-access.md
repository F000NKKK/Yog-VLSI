# Workbench interaction lifetime

The native Workbench server tracks a player's accepted block interaction
separately from an active inventory session. A pending candidate is
established at the accepted block Use Post event and must be confirmed by
the Loader's container Open Post for its inventory menu in that dimension,
before the next server tick. Closing the previous menu as part of opening
a new one does not remove that new candidate. Rejected interactions and
unconfirmed candidates do not grant an active session.

Requests and watcher refreshes use only the player's active Workbench
target, require the player to remain in its dimension and within the
Loader's existing squared inventory reach of 64 from the block center,
and require the exact Workbench block ID. The session stops on menu close,
player leave, block break, world load or when those live conditions no
longer hold. A reload that clears native state requires the player to
reopen the Workbench. Existing packet formats, fabrication prices, saved
balances, inventory mutations and screen layout remain unchanged.

This is a defensive native boundary for both the legacy view and the
optional Yog Script presentation. The Loader beta.8 container event reports
the registry menu type and dimension, not its inventory's exact position.
The accepted same-tick interaction supplies the position; the current
player/reach/block checks are repeated before using it. A stronger menu
identity contract across separately replaced block entities would require
additional host metadata, not client-supplied coordinates.

Verification: exact Loader beta.8 event order and container reach audited
against its shared Java sources and mixin registrations; real Yog CLI
0.61.0 and Rust 1.100 compiled the VLSI project. Five new native tests
cover accepted interactions, matching open, expiration, canceled use,
old-menu close during opening, other users and targets, invalidation,
stale snapshots, exact block ID, dimension and reach. Full native test
suite: 95 passed, 18 existing ignored. No real rendered client was run;
valid interactive opening and editing across game loaders remain a client
verification gate, rather than a claimed end-to-end gameplay result.
