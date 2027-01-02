// Compare authored YS placement and geometry to the superseded Rust controller.
use super::{BlockPos, drain};
use std::sync::Mutex;
use yog_api::{Message, PlacedBlock};
use yog_script_native::{YsDisplayFootprint, ys_Area, ys_Fits};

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
