use super::*;
use crate::{board::Wire, ui::alu::tests::view};
use std::collections::HashMap;
use yog_script_native::YsGraphPositionIndex;

fn raw(position: Option<(f32, f32)>) -> Option<(u32, u32)> {
    position.map(|(x, y)| (x.to_bits(), y.to_bits()))
}

#[test]
fn positions_preserve_every_slot_and_replace_duplicates_bit_exactly() {
    let mut dense = FlowPositions::Dense(YsGraphPositionIndex::new());
    let mut sparse = FlowPositions::Sparse(HashMap::new());
    let bits = [
        0, 0x80000000, 0x7f800000, 0xff800000, 0x7fc01234, 0xffc05678,
    ];
    for slot in 0..=u8::MAX {
        assert_eq!(dense.position(slot), None);
    }
    for sweep in 0..3 {
        for slot in 0..=u8::MAX {
            let slot = slot.wrapping_mul(17);
            let p = (
                f32::from_bits(bits[(usize::from(slot) + sweep) % bits.len()]),
                f32::from_bits(u32::from(slot) + sweep as u32),
            );
            dense.set_position(slot, p);
            sparse.set_position(slot, p);
            assert_eq!(raw(dense.position(slot)), raw(sparse.position(slot)));
        }
        for slot in 0..=u8::MAX {
            assert_eq!(raw(dense.position(slot)), raw(sparse.position(slot)));
        }
    }
}

fn board(count: usize, shape: usize) -> BoardView {
    let mut board = view();
    let prototype = board.chips[0].clone();
    board.chips = (0..count)
        .map(|i| {
            let mut chip = prototype.clone();
            chip.slot = (i * 17) as u8;
            chip.name = i.to_string();
            chip
        })
        .collect();
    if count > 0 {
        for i in 0..count {
            let slot = board.chips[i].slot;
            let source = if i == 0 || shape == 0 {
                Pin::new(Node::In, "N")
            } else {
                let from = if shape == 1 { i - 1 } else { (i - 1) / 2 };
                Pin::new(Node::Chip(board.chips[from].slot), "S")
            };
            board.wires.push(Wire {
                from: source,
                to: Pin::new(Node::Chip(slot), "A"),
            });
            board.wires.push(Wire {
                from: Pin::new(Node::Chip(slot), "S"),
                to: Pin::new(Node::Out, "E"),
            });
        }
    }
    board
}

#[test]
fn dense_flow_layout_matches_sparse_for_all_slots_including_placed_and_duplicates() {
    let placed = |n| match n {
        Node::Chip(17) => Some((-0.0, 17.0)),
        Node::Chip(51) => Some((32.0, -40.0)),
        Node::Out => Some((300.0, 19.0)),
        _ => None,
    };
    let source_y = |p: &Pin| (p.node == Node::In).then_some(-0.0);
    for count in [0, 1, 4, 16, 64, 256] {
        for shape in 0..3 {
            let mut board = board(count, shape);
            if let Some(chip) = board.chips.first().cloned() {
                board.chips.push(chip);
                board.wires.push(Wire {
                    from: Pin::new(Node::Chip(11), "missing"),
                    to: Pin::new(Node::Chip(board.chips[0].slot), "B"),
                });
            }
            let depth = flow_depths(&board);
            let reference = Flow::new(
                &board,
                &placed,
                &source_y,
                FlowPositions::Sparse(HashMap::new()),
            )
            .layout(&depth, (13.5, 23.0));
            let dense = Flow::new(
                &board,
                &placed,
                &source_y,
                FlowPositions::Dense(YsGraphPositionIndex::new()),
            )
            .layout(&depth, (13.5, 23.0));
            let adaptive = flow_layout(&board, &placed, &depth, (13.5, 23.0), &source_y);
            for slot in 0..=u8::MAX {
                assert_eq!(raw(dense.position(slot)), raw(reference.position(slot)));
                assert_eq!(raw(adaptive.position(slot)), raw(reference.position(slot)));
            }
        }
    }
    let mut lazy = FlowPositions::Empty;
    assert_eq!(lazy.position(255), None);
    lazy.set_position(255, (-0.0, 1.0));
    lazy.set_position(255, (0.0, 2.0));
    assert!(matches!(lazy, FlowPositions::Single(255, _)));
    assert_eq!(raw(lazy.position(255)), raw(Some((0.0, 2.0))));
    lazy.set_position(0, (1.0, -0.0));
    assert!(matches!(lazy, FlowPositions::Dense(_)));
    assert_eq!(raw(lazy.position(255)), raw(Some((0.0, 2.0))));
    assert_eq!(raw(lazy.position(0)), raw(Some((1.0, -0.0))));
    assert_eq!(lazy.position(1), None);
}

#[test]
#[ignore = "local release full flow layout benchmark"]
fn flow_position_layout_benchmark() {
    use std::{hint::black_box, time::Instant};

    let placed = |_| None;
    let source_y = |pin: &Pin| (pin.node == Node::In).then_some(20.0);
    for shape in [0, 1, 2] {
        for count in [0, 1, 2, 4, 16, 64, 256] {
            let board = board(count, shape);
            let depth = flow_depths(&board);
            let mut old = Vec::new();
            let mut new = Vec::new();
            let mut forced = Vec::new();
            let iterations = 256;
            for round in 0..7 {
                let measure = |variant| {
                    let start = Instant::now();
                    for _ in 0..iterations {
                        let board = black_box(&board);
                        let positions = match variant {
                            0 => FlowPositions::Sparse(HashMap::new()),
                            1 => FlowPositions::Empty,
                            _ => FlowPositions::Dense(YsGraphPositionIndex::new()),
                        };
                        let positions = Flow::new(board, &placed, &source_y, positions)
                            .layout(black_box(&depth), (13.5, 23.0));
                        for chip in &board.chips {
                            black_box(positions.position(black_box(chip.slot)));
                        }
                    }
                    start.elapsed().as_nanos() as f64 / f64::from(iterations)
                };
                if round % 2 == 0 {
                    old.push(measure(0));
                    new.push(measure(1));
                    forced.push(measure(2));
                } else {
                    forced.push(measure(2));
                    new.push(measure(1));
                    old.push(measure(0));
                }
            }
            old.sort_by(f64::total_cmp);
            new.sort_by(f64::total_cmp);
            forced.sort_by(f64::total_cmp);
            eprintln!(
                "shape={shape} chips={count} sparse={:.2} ns lazy={:.2} ns dense={:.2} ns",
                old[3], new[3], forced[3]
            );
        }
    }
}
