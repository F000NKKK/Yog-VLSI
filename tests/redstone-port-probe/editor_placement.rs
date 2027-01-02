//! Exercise the real authored placement schedule, world writes, and callbacks.
use super::{ANALOG, CALLS, Call, DIGITAL, PORT, drain};
use yog_api::{BlockPos, event::block};
use yog_script_native::{ys_NeedsSupport, ys_PlaceBlock, ys_RefreshCable, ys_RestoreBlocks};

const MARKERS: [&str; 16] = [
    "torch",
    "button",
    "lever",
    "repeater",
    "comparator",
    "redstone_wire",
    "rail",
    "pressure_plate",
    "door",
    "carpet",
    "ladder",
    "sign",
    "banner",
    "tripwire",
    "lantern",
    "vine",
];

fn historical_support(id: &str) -> bool {
    let path = yog_api::yog_ids::game_path(id).unwrap_or(id);
    MARKERS.iter().any(|marker| path.contains(marker))
}

fn pos(index: usize) -> BlockPos {
    BlockPos::new(-29_999_680 + (index % 7) as i32, -64, 17)
}

fn restore_items(pos: BlockPos) {
    CALLS.lock().unwrap().push(Call::RestoreEditorItems(pos));
}

fn restore_port(pos: BlockPos) {
    CALLS.lock().unwrap().push(Call::RestoreEditorPort(pos));
}

fn refresh(dim: &str, index: usize, state: &str) {
    if let Some(error) = ys_RefreshCable(
        dim,
        pos(index),
        yog_api::split_state(state).0,
        ANALOG,
        DIGITAL,
        PORT,
    ) {
        CALLS.lock().unwrap().push(Call::EditorWarning(error));
    }
}

fn historical(dim: &str, states: &[String]) {
    let (hanging, standing): (Vec<_>, Vec<_>) = states
        .iter()
        .enumerate()
        .partition(|(_, state)| historical_support(yog_api::split_state(state).0));
    for (index, state) in standing.into_iter().chain(hanging) {
        let p = pos(index);
        block::set_state(dim, p, state);
        restore_items(p);
        if yog_api::split_state(state).0 == PORT {
            restore_port(p);
        }
    }
    for (index, state) in states.iter().enumerate() {
        refresh(dim, index, state);
    }
}

pub(super) fn cases() {
    let mut states: Vec<String> = [
        "minecraft:stone",
        PORT,
        ANALOG,
        DIGITAL,
        "yog-vlsi:redstone_port[mode=input]",
        "yog-vlsi:redstone_port_extra[mode=input]",
        "minecraft:stone[torch=true]",
        "minecraft:stone[unclosed",
        "мод:блок🌍[x=y]",
        "",
        "[yog-vlsi:redstone_port]",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect();
    for marker in MARKERS {
        for id in [
            format!("minecraft:{marker}"),
            format!("mod:{marker}_extra"),
            format!("{marker}:block"),
            format!("minecraft:prefix_{marker}"),
            format!("unicode:🌍{marker}"),
        ] {
            states.push(id);
        }
    }
    for state in &states {
        let id = yog_api::split_state(state).0;
        assert_eq!(ys_NeedsSupport(id), historical_support(id), "{id}");
    }
    let mut cases = 0;
    let mut records = 0;
    for write in ["ok", "missing", "malformed", "refused"] {
        for outcome in ["ok", "error", "missing", "failed", "malformed"] {
            let dim = format!("restore:{write}:{outcome}");
            for reversed in [false, true] {
                for count in [0, 1, 2, 11, states.len(), 2 * states.len()] {
                    let mut ordered: Vec<_> = states.iter().cycle().take(count).cloned().collect();
                    if reversed {
                        ordered.reverse();
                    }
                    historical(&dim, &ordered);
                    let expected = drain();
                    ys_RestoreBlocks(
                        count as i32,
                        |index| ys_NeedsSupport(yog_api::split_state(&ordered[index as usize]).0),
                        |index| {
                            let p = pos(index as usize);
                            ys_PlaceBlock(
                                &dim,
                                p,
                                &ordered[index as usize],
                                || restore_items(p),
                                || restore_port(p),
                            );
                        },
                        |index| refresh(&dim, index as usize, &ordered[index as usize]),
                    );
                    assert_eq!(
                        drain(),
                        expected,
                        "{dim}, count {count}, reverse {reversed}"
                    );
                    records += expected.len();
                    cases += 1;
                }
            }
        }
    }
    assert_eq!(cases, 240);
    println!(
        "PASS editor placement: {} support IDs, {cases} restoration schedules, {records} ordered SDK/callback records",
        states.len()
    );
}
