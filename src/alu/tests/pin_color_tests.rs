use super::*;
use crate::{ui::alu::tests::view, vm::PortMode};

fn pin_color<'a>(p: &YsGraphContact, chip: &impl Fn(u8) -> Option<&'a ChipView>) -> u32 {
    if p.ys_UsesChipColor() {
        chip_pin_color(p, chip)
    } else {
        p.ys_Color()
    }
}

fn legacy_color(view: &BoardView, p: &YsGraphContact) -> u32 {
    if !p.ys_Usable() {
        return TEXT_DIM;
    }
    match node_from_key(p.ys_Key()) {
        Node::In => crate::res::Colors::PIN_OUTPUT,
        Node::Out => crate::res::Colors::PIN_INPUT,
        Node::Chip(slot) => view
            .chips
            .iter()
            .find(|chip| chip.slot == slot)
            .and_then(|chip| chip.pins.iter().find(|(name, _)| *name == p.ys_Name()))
            .map_or(TEXT_DIM, |(_, mode)| mode.color()),
        Node::Bus(_) if p.ys_Source() => crate::res::Colors::PIN_OUTPUT,
        Node::Bus(_) => crate::res::Colors::PIN_INPUT,
    }
}

fn board(count: usize) -> BoardView {
    let mut result = view();
    let prototype = result.chips[0].clone();
    result.chips = (0..count)
        .map(|i| {
            let mut chip = prototype.clone();
            chip.slot = (i * 17) as u8;
            chip.name = "Chip".into();
            chip.pins.push(("Both".into(), PortMode::Bidirectional));
            chip.active = i % 7 != 6;
            chip
        })
        .collect();
    result
}

fn contacts(board: &BoardView) -> yog_script_native::YsGraphLayout {
    layout(
        board,
        &Default::default(),
        640.0,
        Camera::ys_Default(),
        &|text| text.len() as f32 * 6.0,
    )
}

#[test]
fn pin_color_preserves_first_slot_and_name_including_unwired_duplicate_and_missing_contacts() {
    for count in [0, 1, 4, 16, 64, 256] {
        let mut board = board(count);
        if count > 0 {
            let first = &mut board.chips[0];
            first.pins.insert(0, ("A".into(), PortMode::Output));
            let mut duplicate = first.clone();
            duplicate.pins = vec![
                ("A".into(), PortMode::Input),
                ("Missing".into(), PortMode::Output),
            ];
            board.chips.push(duplicate);
        }
        let layout = contacts(&board);
        let pins = layout.ys_Contacts();
        let chips = ChipLookup::for_pin_colors(&board, pins);
        for p in pins {
            assert_eq!(
                pin_color(p, &|slot| chips.get(slot)),
                legacy_color(&board, p),
                "{count}: {}",
                p.ys_Name()
            );
        }
        for slot in 0..=u8::MAX {
            let p = YsGraphContact::new(
                super::super::layout::node_key(Node::Chip(slot)),
                "Absent".into(),
                Vec2::new(0.0, 0.0),
                1.0,
                true,
                true,
            );
            assert_eq!(
                pin_color(&p, &|slot| chips.get(slot)),
                legacy_color(&board, &p)
            );
        }
    }
}

#[test]
fn full_slot_range_displays_256_instead_of_overflowing() {
    let mut board = view();
    board.chips[0].slot = 255;
    for active in [true, false] {
        board.chips[0].active = active;
        let layout = layout(
            &board,
            &Default::default(),
            640.0,
            Camera::ys_Default(),
            &|text| text.len() as f32 * 2.0,
        );
        let node = layout
            .ys_Nodes()
            .iter()
            .find(|node| super::super::layout::node_from_key(node.ys_Key()) == Node::Chip(255))
            .unwrap();
        assert!(node.ys_Title().starts_with("256 "), "{}", node.ys_Title());
    }
}

#[test]
#[ignore = "local release pin-color lookup including index construction"]
fn pin_color_amortized_cost() {
    use std::{hint::black_box, time::Instant};

    for count in [1, 4, 16, 64, 256] {
        let board = board(count);
        let layout = contacts(&board);
        let pins = layout.ys_Contacts();
        let mut old = Vec::new();
        let mut new = Vec::new();
        for round in 0..9 {
            let legacy = || {
                let start = Instant::now();
                for _ in 0..4096 {
                    for p in black_box(pins) {
                        black_box(legacy_color(black_box(&board), p));
                    }
                }
                start.elapsed().as_nanos() as f64 / 4096.0
            };
            let current = || {
                let start = Instant::now();
                for _ in 0..4096 {
                    let chips = ChipLookup::for_pin_colors(black_box(&board), black_box(pins));
                    if chips.indexed() {
                        for p in pins {
                            black_box(pin_color(p, &|slot| chips.get(slot)));
                        }
                    } else {
                        for p in pins {
                            black_box(pin_color(p, &|slot| ChipLookup::scan(&board.chips, slot)));
                        }
                    }
                }
                start.elapsed().as_nanos() as f64 / 4096.0
            };
            if round % 2 == 0 {
                old.push(legacy());
                new.push(current());
            } else {
                new.push(current());
                old.push(legacy());
            }
        }
        old.sort_by(f64::total_cmp);
        new.sort_by(f64::total_cmp);
        eprintln!(
            "{count} chips, {} contacts: {:.2} -> {:.2} ns",
            pins.len(),
            old[4],
            new[4]
        );
    }
}
