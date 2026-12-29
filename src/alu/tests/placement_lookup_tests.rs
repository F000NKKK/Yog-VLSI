use super::*;
use crate::{
    board::{Pin, Wire},
    ui::alu::{
        flow::{flow_depths, flow_layout},
        tests::view,
    },
};

fn raw(position: Option<(f32, f32)>) -> Option<(u32, u32)> {
    position.map(|(x, y)| (x.to_bits(), y.to_bits()))
}

fn keys() -> Vec<Node> {
    let mut keys = vec![Node::In, Node::Out];
    keys.extend((0..=u8::MAX).map(Node::Chip));
    keys.extend((0..=u8::MAX).map(Node::Bus));
    keys
}

fn board(count: usize) -> BoardView {
    let mut board = view();
    let prototype = board.chips[0].clone();
    board.chips = (0..count)
        .map(|i| {
            let mut chip = prototype.clone();
            chip.slot = (i * 17) as u8;
            chip
        })
        .collect();
    board.wires.clear();
    board.layout.clear();
    for (i, chip) in board.chips.iter().enumerate() {
        let source = if i == 0 {
            Pin::new(Node::In, "N")
        } else {
            Pin::new(Node::Chip(board.chips[i - 1].slot), "S")
        };
        board.wires.push(Wire {
            from: source,
            to: Pin::new(Node::Chip(chip.slot), "A"),
        });
        board.wires.push(Wire {
            from: Pin::new(Node::Chip(chip.slot), "S"),
            to: Pin::new(Node::Out, "E"),
        });
        if i % 2 == 0 {
            board
                .layout
                .push((Node::Chip(chip.slot), (i as f32 * 17.0, i as f32 * 3.0)));
        }
    }
    board
}

#[test]
fn placement_preserves_first_duplicate_missing_and_pending_edits() {
    let keys = keys();
    let mut view = board(256);
    let mut edits = Edits::default();
    let bits = [0, 0x80000000, 0x7f800000, 0xff800000, 0x7fc01234];
    for count in [0, 1, 4, 16, 256, keys.len()] {
        view.layout = keys
            .iter()
            .take(count)
            .enumerate()
            .map(|(i, &key)| (key, (f32::from_bits(bits[i % bits.len()]), i as f32)))
            .collect();
        if let Some(first) = view.layout.first() {
            view.layout.push((first.0, (123.0, 456.0)));
        }
        edits.moved.insert(Node::Chip(255), (-0.0, 0.0));
        edits.moved.insert(Node::Out, (4.0, -0.0));
        let lookup = PlacementLookup::new(&view, &edits);
        let reference = PlacementLookup {
            view: &view,
            edits: &edits,
            index: None,
        };
        for &key in &keys {
            assert_eq!(raw(lookup.position(key)), raw(reference.position(key)));
        }
        if count == 0 {
            assert!(lookup.index.is_none());
        } else if count == keys.len() {
            assert!(lookup.index.is_some());
        }
    }
    let empty = board(0);
    assert!(PlacementLookup::new(&empty, &edits).index.is_none());
}

#[test]
fn indexed_placement_matches_complete_flow_on_partially_placed_boards() {
    for count in [0, 1, 4, 16, 64, 256] {
        let mut view = board(count);
        view.layout.push((Node::Out, (300.0, 19.0)));
        view.layout.push((Node::In, (0.0, -0.0)));
        view.layout.push((Node::Chip(0), (999.0, 999.0)));
        let mut edits = Edits::default();
        edits.moved.insert(Node::Chip(17), (41.0, -20.0));
        let lookup = PlacementLookup::new(&view, &edits);
        let reference = PlacementLookup {
            view: &view,
            edits: &edits,
            index: None,
        };
        let depth = flow_depths(&view);
        let source = |pin: &Pin| (pin.node == Node::In).then_some(20.0);
        let old = flow_layout(
            &view,
            &|node| reference.position(node),
            &depth,
            (13.5, 23.0),
            &source,
        );
        let new = flow_layout(
            &view,
            &|node| lookup.position(node),
            &depth,
            (13.5, 23.0),
            &source,
        );
        for slot in 0..=u8::MAX {
            assert_eq!(raw(old.position(slot)), raw(new.position(slot)));
        }
    }
}

#[test]
#[ignore = "local release full flow layout including placement index"]
fn placed_flow_layout_benchmark() {
    use std::{hint::black_box, time::Instant};

    for count in [4, 16, 64, 256] {
        let view = board(count);
        let edits = Edits::default();
        let depth = flow_depths(&view);
        let source = |pin: &Pin| (pin.node == Node::In).then_some(20.0);
        let mut times = [Vec::new(), Vec::new()];
        for round in 0..7 {
            for mode in [round % 2, 1 - round % 2] {
                let start = Instant::now();
                for _ in 0..256 {
                    let view = black_box(&view);
                    let lookup = if mode == 0 {
                        PlacementLookup {
                            view,
                            edits: &edits,
                            index: None,
                        }
                    } else {
                        PlacementLookup::new(view, &edits)
                    };
                    let at = flow_layout(
                        view,
                        &|node| lookup.position(node),
                        black_box(&depth),
                        (13.5, 23.0),
                        &source,
                    );
                    for chip in &view.chips {
                        let node = Node::Chip(black_box(chip.slot));
                        black_box(lookup.position(node).or_else(|| at.position(chip.slot)));
                    }
                }
                times[mode].push(start.elapsed().as_nanos() as f64 / 256.0);
            }
        }
        for time in &mut times {
            time.sort_by(f64::total_cmp);
        }
        eprintln!("{count}: {:.2} -> {:.2} ns", times[0][3], times[1][3]);
    }
}
