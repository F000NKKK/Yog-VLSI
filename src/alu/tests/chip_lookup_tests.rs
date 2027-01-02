use super::*;
use crate::{
    board::{Pin, Wire},
    ui::alu::tests::view,
};

fn board(count: usize, wires: usize) -> BoardView {
    let mut board = view();
    let prototype = board.chips[0].clone();
    board.chips = (0..count)
        .map(|index| {
            let mut chip = prototype.clone();
            chip.slot = (index * 17) as u8;
            chip.name = index.to_string();
            chip
        })
        .collect();
    board.wires = (0..wires)
        .map(|index| Wire {
            from: Pin::new(Node::Chip(index as u8), "S"),
            to: Pin::new(Node::Chip((index + 1) as u8), "A"),
        })
        .collect();
    board
}

#[test]
fn lookup_retains_first_duplicate_and_missing_slots_in_both_paths() {
    for count in [0, 1, 4, 16, 64, 256] {
        for wires in [0, 1, 32, 256] {
            let mut view = board(count, wires);
            if let Some(chip) = view.chips.first().cloned() {
                let mut duplicate = chip;
                duplicate.name = "duplicate".into();
                view.chips.push(duplicate);
            }
            let lookup = ChipLookup::new(&view);
            for slot in 0..=u8::MAX {
                match (view.chips.iter().find(|c| c.slot == slot), lookup.get(slot)) {
                    (Some(expected), Some(actual)) => assert!(std::ptr::eq(expected, actual)),
                    (None, None) => {}
                    _ => panic!("missing or changed slot: {slot}"),
                }
            }
        }
    }
    assert!(ChipLookup::new(&board(4, 1)).index.is_none());
    assert!(ChipLookup::new(&board(256, 1024)).index.is_some());
    let mut panels = board(256, 1024);
    for wire in &mut panels.wires {
        wire.from.node = Node::In;
        wire.to.node = Node::Out;
    }
    assert!(ChipLookup::new(&panels).index.is_none());
}

#[test]
#[ignore = "local release chip lookup benchmark"]
fn chip_lookup_cost() {
    use std::{hint::black_box, time::Instant};

    for count in [4, 16, 64, 256] {
        let view = board(count, count * 4);
        let lookup = ChipLookup::new(&view);
        let requests: Vec<u8> = (0..4096)
            .map(|index| ((index % count) * 17) as u8)
            .collect();
        let mut old = Vec::new();
        let mut new = Vec::new();
        for round in 0..7 {
            let measure = |legacy| {
                let start = Instant::now();
                for &slot in &requests {
                    let slot = black_box(slot);
                    let result = if legacy {
                        black_box(&view.chips).iter().find(|c| c.slot == slot)
                    } else {
                        black_box(&lookup).get(slot)
                    };
                    black_box(result);
                }
                start.elapsed().as_nanos() as f64 / requests.len() as f64
            };
            if round % 2 == 0 {
                old.push(measure(true));
                new.push(measure(false));
            } else {
                new.push(measure(false));
                old.push(measure(true));
            }
        }
        old.sort_by(f64::total_cmp);
        new.sort_by(f64::total_cmp);
        eprintln!("{count}: {:.2} -> {:.2} ns", old[3], new[3]);
    }
}

#[test]
#[ignore = "local release index construction plus actual endpoint lookup"]
fn chip_lookup_amortized_cost() {
    use std::{hint::black_box, time::Instant};

    for count in [4, 16, 64, 256] {
        let view = board(count, count * 4);
        let requests: Vec<_> = view
            .wires
            .iter()
            .flat_map(|w| [w.from.node, w.to.node])
            .filter_map(|node| match node {
                Node::Chip(slot) => Some(slot),
                _ => None,
            })
            .collect();
        let mut old = Vec::new();
        let mut new = Vec::new();
        for round in 0..7 {
            let measure = |legacy| {
                let start = Instant::now();
                for _ in 0..2048 {
                    if legacy {
                        for &slot in &requests {
                            let slot = black_box(slot);
                            black_box(black_box(&view.chips).iter().find(|c| c.slot == slot));
                        }
                    } else {
                        let lookup = ChipLookup::new(black_box(&view));
                        for &slot in &requests {
                            let slot = black_box(slot);
                            black_box(lookup.get(slot));
                        }
                    }
                }
                start.elapsed().as_nanos() as f64 / 2048.0
            };
            if round % 2 == 0 {
                old.push(measure(true));
                new.push(measure(false));
            } else {
                new.push(measure(false));
                old.push(measure(true));
            }
        }
        old.sort_by(f64::total_cmp);
        new.sort_by(f64::total_cmp);
        eprintln!(
            "{count}, {} endpoints: {:.2} -> {:.2} ns",
            requests.len(),
            old[3],
            new[3]
        );
    }
}

#[test]
fn pin_color_workload_indexes_only_usable_chip_contacts() {
    use crate::ui::alu::{Camera, Edits, layout::layout};
    let small = board(1, 0);
    let large = board(64, 0);
    let contacts = |view: &BoardView| {
        layout(
            view,
            &Edits::default(),
            640.0,
            Camera::ys_Default(),
            &|text| text.len() as f32 * 4.0,
        )
    };
    assert!(
        ChipLookup::for_pin_colors(&small, contacts(&small).ys_Contacts())
            .index
            .is_none()
    );
    let layout = contacts(&large);
    let pins = layout.ys_Contacts();
    assert!(ChipLookup::for_pin_colors(&large, pins).index.is_some());
    let panel_or_disabled: Vec<YsGraphContact> = pins
        .iter()
        .map(|pin| {
            YsGraphContact::new(
                pin.ys_Key(),
                pin.ys_Name().to_owned(),
                pin.ys_Position(),
                pin.ys_Reach(),
                pin.ys_Source(),
                pin.ys_Usable()
                    && !matches!(
                        crate::ui::alu::layout::node_from_key(pin.ys_Key()),
                        Node::Chip(_)
                    ),
            )
        })
        .collect();
    assert!(
        ChipLookup::for_pin_colors(&large, &panel_or_disabled)
            .index
            .is_none()
    );
}
