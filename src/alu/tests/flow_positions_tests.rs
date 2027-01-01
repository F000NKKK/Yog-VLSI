use super::super::column_order::{UNKNOWN, UNKNOWN_STEP};
use super::super::{GAP, HEAD, ROW};
use super::*;
use crate::{board::Wire, ui::alu::tests::view};
use std::collections::HashMap;

fn raw(position: Option<(f32, f32)>) -> Option<(u32, u32)> {
    position.map(|(x, y)| (x.to_bits(), y.to_bits()))
}

#[test]
fn positions_preserve_every_slot_and_replace_duplicates_bit_exactly() {
    let mut authored = FlowPositions::new();
    let mut sparse = FlowPositions::Sparse(HashMap::new());
    let bits = [
        0, 0x80000000, 0x7f800000, 0xff800000, 0x7fc01234, 0xffc05678,
    ];
    for slot in 0..=u8::MAX {
        assert_eq!(authored.position(slot), None);
    }
    for sweep in 0..3 {
        for slot in 0..=u8::MAX {
            let slot = slot.wrapping_mul(17);
            let p = (
                f32::from_bits(bits[(usize::from(slot) + sweep) % bits.len()]),
                f32::from_bits(u32::from(slot) + sweep as u32),
            );
            authored.set_position(slot, p);
            sparse.set_position(slot, p);
            assert_eq!(raw(authored.position(slot)), raw(sparse.position(slot)));
        }
        for slot in 0..=u8::MAX {
            assert_eq!(raw(authored.position(slot)), raw(sparse.position(slot)));
        }
    }
}

#[test]
fn authored_positions_allocate_only_when_the_second_distinct_slot_is_inserted() {
    use crate::test_alloc::measured;
    use std::hint::black_box;

    let mut positions = None;
    assert_eq!(
        measured(|| {
            positions = Some(black_box(FlowPositions::new()));
        }),
        0
    );
    let mut positions = positions.unwrap();
    assert_eq!(
        measured(|| {
            positions.set_position(255, black_box((-0.0, 1.0)));
            for _ in 0..256 {
                positions.set_position(255, black_box((0.0, 2.0)));
                black_box(positions.position(255));
            }
        }),
        0
    );
    assert_eq!(
        measured(|| {
            positions.set_position(0, black_box((1.0, -0.0)));
        }),
        2
    );
    assert_eq!(
        measured(|| {
            for slot in 0..=u8::MAX {
                positions.set_position(slot, black_box((f32::from(slot), -0.0)));
                black_box(positions.position(slot));
            }
        }),
        0
    );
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
            let dense = Flow::new(&board, &placed, &source_y, FlowPositions::dense_reference())
                .layout(&depth, (13.5, 23.0));
            let adaptive = flow_layout(&board, &placed, &depth, (13.5, 23.0), &source_y);
            for slot in 0..=u8::MAX {
                assert_eq!(raw(dense.position(slot)), raw(reference.position(slot)));
                assert_eq!(raw(adaptive.position(slot)), raw(reference.position(slot)));
            }
        }
    }
    let mut lazy = FlowPositions::new();
    assert_eq!(lazy.position(255), None);
    lazy.set_position(255, (-0.0, 1.0));
    lazy.set_position(255, (0.0, 2.0));
    assert_eq!(raw(lazy.position(255)), raw(Some((0.0, 2.0))));
    lazy.set_position(0, (1.0, -0.0));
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
                            1 => FlowPositions::new(),
                            _ => FlowPositions::dense_reference(),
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

// Historical production ranking allocated a fresh Vec on every nontrivial sort.
fn fresh_sort(column: &mut [&ChipView], key: &dyn Fn(u8) -> Option<f32>) {
    if column.len() < 2 {
        return;
    }
    let mut ranked: Vec<_> = column
        .iter()
        .enumerate()
        .map(|(i, &chip)| {
            (
                key(chip.slot).unwrap_or(i as f32 * UNKNOWN_STEP + UNKNOWN),
                chip,
            )
        })
        .collect();
    ranked.sort_by(|(a, ac), (b, bc)| a.total_cmp(b).then(ac.slot.cmp(&bc.slot)));
    for (chip, (_, sorted)) in column.iter_mut().zip(ranked) {
        *chip = sorted;
    }
}

fn fresh_stack(flow: &mut Flow<'_>, column: &[&ChipView], x: f32) {
    let mut y = EDGE;
    for chip in column {
        let want = flow
            .fed_from(chip.slot)
            .map_or(y, |m| (m - HEAD - ROW / 2.0).max(y));
        flow.at.set_position(chip.slot, (x, want));
        y = want + chip_height(chip) + GAP;
    }
}

fn layered_board(count: usize, width: usize) -> BoardView {
    let mut graph = board(count, 0);
    graph.wires.clear();
    for i in 0..count {
        let slot = graph.chips[i].slot;
        let from = if i < width {
            Pin::new(Node::In, "N")
        } else {
            Pin::new(Node::Chip(graph.chips[i - width].slot), "S")
        };
        graph.wires.push(Wire {
            from,
            to: Pin::new(Node::Chip(slot), "A"),
        });
        graph.wires.push(Wire {
            from: Pin::new(Node::Chip(slot), "S"),
            to: Pin::new(Node::Out, "E"),
        });
    }
    graph
}

#[test]
fn reusable_order_matches_fresh_for_layered_flow() {
    let source_y = |p: &Pin| (p.node == Node::In).then_some(-0.0);
    for count in [0, 1, 2, 4, 16, 64, 256] {
        for width in [1, 2, 3, 4, 16, 256] {
            let graph = layered_board(count, width);
            let depth = flow_depths(&graph);
            for partly_placed in [false, true] {
                let placed = |n| match n {
                    Node::Chip(slot) if partly_placed && slot % 3 == 0 => Some((17.0, -40.0)),
                    _ => None,
                };
                let old = Flow::new(&graph, &placed, &source_y, FlowPositions::new())
                    .layout_ordered(&depth, (13.5, 23.0), fresh_sort, fresh_stack);
                let new = flow_layout(&graph, &placed, &depth, (13.5, 23.0), &source_y);
                for slot in 0..=u8::MAX {
                    assert_eq!(raw(old.position(slot)), raw(new.position(slot)));
                }
            }
        }
    }
}

#[test]
#[ignore = "local release whole-flow ranking benchmark"]
fn reusable_order_benchmark() {
    use std::{hint::black_box, time::Instant};
    let placed = |_| None;
    let source_y = |p: &Pin| (p.node == Node::In).then_some(20.0);
    for count in [2, 16, 64, 256] {
        for width in [2, 4, 16, 256] {
            let graph = layered_board(count, width);
            let depth = flow_depths(&graph);
            let iterations = 256;
            let measure = |fresh| {
                let start = Instant::now();
                for _ in 0..iterations {
                    let flow =
                        Flow::new(black_box(&graph), &placed, &source_y, FlowPositions::new());
                    let result = if fresh {
                        flow.layout_ordered(
                            black_box(&depth),
                            (13.5, 23.0),
                            fresh_sort,
                            fresh_stack,
                        )
                    } else {
                        flow.layout(black_box(&depth), (13.5, 23.0))
                    };
                    for chip in &graph.chips {
                        black_box(result.position(black_box(chip.slot)));
                    }
                }
                start.elapsed().as_nanos() as f64 / f64::from(iterations)
            };
            let mut samples = [Vec::new(), Vec::new()];
            for round in 0..9 {
                for offset in 0..2 {
                    let i = (round + offset) % 2;
                    samples[i].push(measure(i == 0));
                }
            }
            for sample in &mut samples {
                sample.sort_by(f64::total_cmp);
            }
            eprintln!(
                "count={count} width={width} fresh={:.2} ns reused={:.2} ns",
                samples[0][4], samples[1][4]
            );
        }
    }
}

#[test]
fn generated_column_stack_preserves_native_world_geometry() {
    let mut random = 0x8c4a_f983_u32;
    for batch in 0..256 {
        let mut actual_floor = EDGE;
        let mut floor = EDGE;
        for rank in 0..1024 {
            random = random.wrapping_mul(1664525).wrapping_add(1013904223);
            let feed = match (batch + rank) % 13 {
                0 => None,
                1 => Some(0.0),
                2 => Some(-0.0),
                3 => Some(f32::NAN),
                4 => Some(f32::NEG_INFINITY),
                5 if rank > 900 => Some(f32::INFINITY),
                _ => Some(f32::from_bits(random)),
            };
            let h = HEAD + ((random % 512 + 1) as f32) * ROW + 2.0;
            let reference = feed.map_or(floor, |mean| (mean - HEAD - ROW / 2.0).max(floor));
            let actual = YsGraphColumnLayout::ys_Place(actual_floor, feed);
            assert_eq!(actual.to_bits(), reference.to_bits());
            floor = reference + h + GAP;
            actual_floor = YsGraphColumnLayout::ys_Advance(actual, h);
            assert_eq!(actual_floor.to_bits(), floor.to_bits());
        }
    }
}

#[test]
fn authored_sweeps_and_optional_feed_match_previous_policy() {
    for maximum in 0..=255 {
        let mut actual = Vec::new();
        YsGraphColumnLayout::ys_VisitSweeps(maximum, |depth, backward, combine| {
            actual.push((depth, backward, combine));
        });
        let expected: Vec<_> = (0..=maximum)
            .map(|depth| (depth, false, false))
            .chain((0..maximum).rev().map(|depth| (depth, true, false)))
            .chain((0..=maximum).map(|depth| (depth, false, true)))
            .collect();
        assert_eq!(actual, expected);
    }
    let inputs = [
        None,
        Some(-0.0),
        Some(0.0),
        Some(1.0),
        Some(-3.0),
        Some(f32::INFINITY),
        Some(f32::NEG_INFINITY),
        Some(f32::from_bits(0x7fc01234)),
    ];
    for a in inputs {
        for b in inputs {
            for combine in [false, true] {
                let old = match (a, b) {
                    (Some(a), Some(b)) if combine => Some((a + b) / 2.0),
                    (a, b) => a.or(b),
                };
                let new = YsGraphColumnLayout::ys_ResolveFeed(a, b, combine);
                assert_eq!(new.map(f32::to_bits), old.map(f32::to_bits));
            }
        }
    }
}
