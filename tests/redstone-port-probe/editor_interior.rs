//! Compare complete sparse-editor cleanup against the previous host loop.
use super::{ANALOG, CALLS, Call, DIGITAL, PORT, drain};
use std::sync::Mutex;
use yog_api::{BlockPos, Message, PlacedBlock, event::world};
use yog_script_native::{YsEditorRegion, ys_ClearInterior, ys_RefreshCable};

static BLOCKS: Mutex<Vec<PlacedBlock>> = Mutex::new(Vec::new());

pub(super) fn reply() -> Vec<u8> {
    BLOCKS.lock().unwrap().to_bytes()
}

fn warn(error: &str) {
    CALLS
        .lock()
        .unwrap()
        .push(Call::EditorWarning(error.into()));
}

fn forget(pos: BlockPos) {
    CALLS.lock().unwrap().push(Call::ForgetEditorPort(pos));
}

fn historical(dim: &str, from: BlockPos, to: BlockPos) {
    for PlacedBlock { pos, state } in world::scan_region(dim, from, to) {
        let id = yog_api::split_state(&state).0;
        world::set_block(dim, pos, "minecraft:air");
        if let Some(error) = ys_RefreshCable(dim, pos, id, ANALOG, DIGITAL, PORT) {
            warn(&error);
        }
        if id == PORT {
            forget(pos);
        }
    }
}

pub(super) fn cases() {
    let states = [
        "minecraft:stone",
        ANALOG,
        DIGITAL,
        PORT,
        "yog-vlsi:analog_cable[connected=true]",
        "yog-vlsi:digital_cable[connected=false]",
        "yog-vlsi:redstone_port[mode=input]",
        "yog-vlsi:redstone_port_extra[mode=input]",
        "yog-vlsi:analog_cable_extra",
        "yog-vlsi:redstone_port[unclosed",
        "[yog-vlsi:redstone_port]",
        "",
        "мод:блок🌍[x=y]",
    ];
    let from = BlockPos::new(-29_999_680, -64, 17);
    let to = BlockPos::new(-29_999_649, -33, 48);
    let region = YsEditorRegion::new(from.x, from.y, from.z, to.x, to.y, to.z);
    let mut cases = 0;
    let mut records = 0;
    for scan in ["ok", "missing", "malformed"] {
        for refresh in ["ok", "error", "missing", "failed", "malformed"] {
            for write in ["ok", "missing", "malformed", "refused"] {
                for count in [0, 1, states.len(), 3 * states.len()] {
                    *BLOCKS.lock().unwrap() = (0..count)
                        .map(|index| PlacedBlock {
                            pos: BlockPos::new(
                                from.x + (index % 3) as i32,
                                from.y + (index % 5) as i32,
                                from.z,
                            ),
                            state: states[index % states.len()].into(),
                        })
                        .collect();
                    let dim = format!("interior:{scan}:{refresh}:{write}");
                    assert!(drain().is_empty());
                    historical(&dim, from, to);
                    let expected = drain();
                    if scan != "ok" || count == 0 {
                        assert_eq!(expected.len(), 1);
                    } else {
                        assert_eq!(
                            expected
                                .iter()
                                .filter(|c| matches!(c, Call::SetBlock(..)))
                                .count(),
                            count
                        );
                        let ports = (0..count)
                            .filter(|i| yog_api::split_state(states[i % states.len()]).0 == PORT)
                            .count();
                        assert_eq!(
                            expected
                                .iter()
                                .filter(|c| matches!(c, Call::ForgetEditorPort(_)))
                                .count(),
                            ports
                        );
                    }
                    ys_ClearInterior(&dim, region, warn, forget);
                    assert_eq!(drain(), expected, "{dim}, count {count}");
                    records += expected.len();
                    cases += 1;
                }
            }
        }
    }
    assert_eq!(cases, 240);
    println!(
        "PASS editor interior: {cases} sparse snapshot cases, {records} exact ordered SDK/callback records"
    );
}

fn capture(pos: BlockPos, relative: BlockPos, state: &str) {
    CALLS
        .lock()
        .unwrap()
        .push(Call::EditorCapture(pos, relative, state.into()));
}

pub(super) fn capture_cases() {
    let states = [
        "minecraft:stone",
        PORT,
        "minecraft:repeater[delay=4]",
        "мод:блок🌍[x=y]",
        "",
        "minecraft:chest[facing=east]",
    ];
    let mut cases = 0;
    let mut records = 0;
    for origin in [BlockPos::new(0, 10, 0), BlockPos::new(-29_999_680, -64, 17)] {
        for size in [1, 16, 256] {
            let end = BlockPos::new(
                origin.x + size - 1,
                origin.y + size - 1,
                origin.z + size - 1,
            );
            let region = YsEditorRegion::new(origin.x, origin.y, origin.z, end.x, end.y, end.z);
            for count in [0, 1, 6, 18] {
                for reverse in [false, true] {
                    let mut blocks: Vec<_> = (0..count)
                        .map(|i| PlacedBlock {
                            pos: BlockPos::new(
                                origin.x + i as i32 % size,
                                origin.y + (i as i32 * 3) % size,
                                origin.z,
                            ),
                            state: states[i % states.len()].into(),
                        })
                        .collect();
                    if reverse {
                        blocks.reverse();
                    }
                    *BLOCKS.lock().unwrap() = blocks;
                    for result in ["ok", "missing", "malformed"] {
                        let dim = format!("interior:{result}:capture");
                        for PlacedBlock { pos, state } in world::scan_region(&dim, origin, end) {
                            capture(
                                pos,
                                BlockPos::new(pos.x - origin.x, pos.y - origin.y, pos.z - origin.z),
                                &state,
                            );
                        }
                        let expected = drain();
                        assert_eq!(expected.len(), if result == "ok" { count + 1 } else { 1 });
                        yog_script_native::ys_Capture(&dim, region, capture);
                        assert_eq!(
                            drain(),
                            expected,
                            "{dim}, {origin:?}, {size}, {count}, {reverse}"
                        );
                        records += expected.len();
                        cases += 1;
                    }
                }
            }
        }
    }
    assert_eq!(cases, 144);
    println!(
        "PASS editor capture: {cases} region snapshots, {records} ordered scan/capture records"
    );
}
