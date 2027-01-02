// Compare authored YS placement and geometry to the superseded Rust controller.
use super::{drain, BlockPos};
use std::sync::Mutex;
use yog_api::{Message, PlacedBlock};
use yog_script_native::{
    ys_Area, ys_Clear, ys_Fits, ys_RefundPart, ys_RejectPlacement, ys_Remove, ys_Stand,
    ys_TryPlace, ys_TryResize, YsDisplayFootprint,
};

static BLOCKS: Mutex<Vec<PlacedBlock>> = Mutex::new(Vec::new());
pub(super) fn reply() -> Vec<u8> {
    BLOCKS.lock().unwrap().to_bytes()
}

fn area(pos: BlockPos, direction: (i32, i32), size: i32) -> (BlockPos, BlockPos) {
    let n = size - 1;
    let x = pos.x + direction.0 * n;
    let z = pos.z + direction.1 * n;
    (
        BlockPos::new(pos.x.min(x), pos.y, pos.z.min(z)),
        BlockPos::new(pos.x.max(x), pos.y + n, pos.z.max(z)),
    )
}

fn inside((from, to): (BlockPos, BlockPos), pos: BlockPos) -> bool {
    (from.x..=to.x).contains(&pos.x)
        && (from.y..=to.y).contains(&pos.y)
        && (from.z..=to.z).contains(&pos.z)
}

fn block(pos: BlockPos) -> PlacedBlock {
    PlacedBlock {
        pos,
        state: "minecraft:stone".into(),
    }
}

pub(super) fn cases() {
    let mut cases = 0;
    for (facing, direction) in [
        ("north", (-1, 0)),
        ("south", (1, 0)),
        ("east", (0, -1)),
        ("west", (0, 1)),
    ] {
        for y in [-64, 64, 318, 319] {
            let origin = BlockPos::new(-16, y, 31);
            for size in [1, 2, 8] {
                let requested = area(origin, direction, size);
                let actual = ys_Area(origin, facing, size);
                assert_eq!((actual.ys_From(), actual.ys_To()), requested);
                for old_size in [0, 1, 2, 8] {
                    let old = area(origin, direction, old_size);
                    let old_ys = ys_Area(origin, facing, old_size);
                    assert_eq!((old_ys.ys_From(), old_ys.ys_To()), old);
                    for (dimension, blocks) in [
                        ("placement:empty", vec![]),
                        ("placement:anchor", vec![block(origin)]),
                        ("placement:own", vec![block(origin), block(old.1)]),
                        ("placement:foreign", vec![block(origin), block(requested.1)]),
                        ("placement:missing", vec![]),
                        ("placement:malformed", vec![]),
                    ] {
                        *BLOCKS.lock().unwrap() = blocks;
                        let expected = requested.1.y <= 319
                            && yog_api::event::world::scan_region(
                                dimension,
                                requested.0,
                                requested.1,
                            )
                            .iter()
                            .all(|b| b.pos == origin || inside(old, b.pos));
                        let expected_calls = drain();
                        assert_eq!(
                            ys_Fits(
                                dimension,
                                origin,
                                YsDisplayFootprint::new(requested.0, requested.1),
                                YsDisplayFootprint::new(old.0, old.1)
                            ),
                            expected
                        );
                        assert_eq!(drain(), expected_calls);
                        assert_eq!(expected_calls.len(), usize::from(requested.1.y <= 319));
                        cases += 1;
                    }
                }
            }
        }
    }
    assert_eq!(cases, 1152);
    println!(
        "PASS {cases} display placement cases, dimensions, geometry, invalid old size and exact ScanRegion frames"
    );
}

/// Match the historical native resize sequence, including all best-effort
/// failures and an exact ordered capture of the real SDK's packed request.
pub(super) fn effects() {
    let mut cases = 0;
    for (facing, direction) in [
        ("north", (-1, 0)),
        ("south", (1, 0)),
        ("east", (0, -1)),
        ("west", (0, 1)),
    ] {
        for y in [-64, 64, 318, 319] {
            let at = BlockPos::new(-16, y, 31);
            for (old_size, size) in [(0, 1), (8, 2), (1, 8)] {
                let old = area(at, direction, old_size);
                let next = area(at, direction, size);
                for dim in [
                    "effects:ok",
                    "effects:missing",
                    "effects:refused",
                    "effects:malformed",
                    "玩家🌍",
                ] {
                    yog_api::event::world::fill_region(
                        dim,
                        old.0,
                        old.1,
                        yog_api::yog_ids::game::AIR,
                    );
                    yog_api::event::world::fill_region(
                        dim,
                        next.0,
                        next.1,
                        format!("yog-vlsi:display_part[facing={facing}]"),
                    );
                    yog_api::event::block::set_state(
                        dim,
                        at,
                        format!("yog-vlsi:display[facing={facing}]"),
                    );
                    let expected = drain();
                    ys_Clear(dim, YsDisplayFootprint::new(old.0, old.1));
                    ys_Stand(dim, at, YsDisplayFootprint::new(next.0, next.1), facing);
                    assert_eq!(drain(), expected);
                    assert_eq!(expected.len(), 3);
                    cases += 1;
                }
            }
        }
    }
    assert_eq!(cases, 240);
    println!("PASS {cases} display placement/removal effect sequences (720 exact packed calls)");
}

/// Rejected placements always clear the block before probing the player,
/// skip the refund only in creative, and send the warning even if a write fails.
pub(super) fn refunds() {
    let players = [
        "player:live",
        "player:empty",
        "player:unicode",
        "player:entity-missing",
        "player:entity-bad",
        "player:entity-unavailable",
        "player:missing",
        "player:bad",
        "player:unavailable",
    ];
    let dimensions = [
        "effects:ok",
        "effects:missing",
        "effects:refused",
        "effects:malformed",
        "玩家🌍",
    ];
    let mut cases = 0;
    let mut calls = 0;
    for player in players {
        refund_oracle(player);
        let expected = drain();
        ys_RefundPart(player);
        assert_eq!(drain(), expected);
        assert_eq!(expected.len(), if player == "player:live" { 1 } else { 2 });
        calls += expected.len();
        cases += 1;
        for dimension in dimensions {
            let at = BlockPos::new(-16, 319, 31);
            let message = "Нет места для дисплея 🌍";
            yog_api::event::block::set_state(dimension, at, yog_api::yog_ids::game::AIR);
            refund_oracle(player);
            yog_api::event::chat::actionbar(player, message);
            let expected = drain();
            ys_RejectPlacement(dimension, at, player, message);
            assert_eq!(drain(), expected);
            assert_eq!(expected.len(), if player == "player:live" { 3 } else { 4 });
            calls += expected.len();
            cases += 1;
        }
    }
    assert_eq!(cases, 54);
    assert_eq!(calls, 192);
    println!(
        "PASS {cases} display placement denial and part refund cases ({calls} exact packed SDK calls)"
    );
}

fn refund_oracle(player: &str) {
    if !yog_api::event::player::info(player)
        .is_some_and(|p| p.gamemode == yog_api::yog_ids::gamemode::CREATIVE)
    {
        yog_api::event::player::give_item(player, "yog-vlsi:display", 1u32);
    }
}

/// Compare the complete authored placement/resize transitions including exact
/// world calls, unchanged size, rejected growth, and persisted commit order.
pub(super) fn transitions() {
    let mut cases = 0;
    for (facing, direction) in [
        ("north", (-1, 0)),
        ("south", (1, 0)),
        ("east", (0, -1)),
        ("west", (0, 1)),
    ] {
        for y in [-64, 64, 318, 319] {
            let at = BlockPos::new(-16, y, 31);
            for (current, requested) in [
                (0u16, 0u16),
                (1, 0),
                (1, 1),
                (8, 2),
                (1, 8),
                (8, 8),
                (1, 1024),
                (1, 65535),
            ] {
                let size = requested.clamp(1, 1024);
                let old = area(at, direction, i32::from(current));
                let next = area(at, direction, i32::from(size));
                for (dimension, blocks) in [
                    ("placement:empty", vec![]),
                    ("placement:own", vec![block(at), block(old.1)]),
                    ("placement:foreign", vec![block(at), block(next.1)]),
                    ("placement:missing", vec![]),
                    ("placement:malformed", vec![]),
                ] {
                    *BLOCKS.lock().unwrap() = blocks;
                    let change = size != current;
                    let fits = !change
                        || (next.1.y <= 319
                            && yog_api::event::world::scan_region(dimension, next.0, next.1)
                                .iter()
                                .all(|b| b.pos == at || inside(old, b.pos)));
                    if change && fits {
                        yog_api::event::world::fill_region(
                            dimension,
                            old.0,
                            old.1,
                            yog_api::yog_ids::game::AIR,
                        );
                    }
                    let before_commit = drain();
                    if change && fits {
                        yog_api::event::world::fill_region(
                            dimension,
                            next.0,
                            next.1,
                            format!("yog-vlsi:display_part[facing={facing}]"),
                        );
                        yog_api::event::block::set_state(
                            dimension,
                            at,
                            format!("yog-vlsi:display[facing={facing}]"),
                        );
                    }
                    let after_commit = drain();
                    let mut commits = 0;
                    let actual = ys_TryResize(dimension, at, facing, current, size, |value| {
                        commits += 1;
                        assert_eq!(value, size);
                        assert_eq!(drain(), before_commit);
                    });
                    assert_eq!(actual, fits);
                    if change && fits {
                        assert_eq!(commits, 1);
                        assert_eq!(drain(), after_commit);
                    } else {
                        assert_eq!(commits, 0);
                        assert_eq!(drain(), before_commit);
                    }
                    cases += 1;
                }
            }
            let next = area(at, direction, 8);
            for (dimension, blocks) in [
                ("placement:empty", vec![]),
                ("placement:anchor", vec![block(at)]),
                ("placement:foreign", vec![block(next.1)]),
                ("placement:missing", vec![]),
                ("placement:malformed", vec![]),
            ] {
                *BLOCKS.lock().unwrap() = blocks;
                let player = "player:unicode";
                let message = "Нет места 🌍";
                let fits = next.1.y <= 319
                    && yog_api::event::world::scan_region(dimension, next.0, next.1)
                        .iter()
                        .all(|b| b.pos == at);
                if fits {
                    yog_api::event::world::fill_region(
                        dimension,
                        next.0,
                        next.1,
                        format!("yog-vlsi:display_part[facing={facing}]"),
                    );
                    yog_api::event::block::set_state(
                        dimension,
                        at,
                        format!("yog-vlsi:display[facing={facing}]"),
                    );
                } else {
                    yog_api::event::block::set_state(dimension, at, yog_api::yog_ids::game::AIR);
                    refund_oracle(player);
                    yog_api::event::chat::actionbar(player, message);
                }
                let expected = drain();
                let actual = ys_TryPlace(dimension, at, facing, 8);
                assert_eq!(actual, fits);
                if !actual {
                    ys_RejectPlacement(dimension, at, player, message);
                }
                assert_eq!(drain(), expected);
                yog_api::event::world::fill_region(
                    dimension,
                    next.0,
                    next.1,
                    yog_api::yog_ids::game::AIR,
                );
                let expected_removal = drain();
                ys_Remove(dimension, at, facing, 8);
                assert_eq!(drain(), expected_removal);
                cases += 1;
            }
        }
    }
    assert_eq!(cases, 720);
    println!("PASS {cases} complete display transitions (exact calls, persisted commit order)");
}
