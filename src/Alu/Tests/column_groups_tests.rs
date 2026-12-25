use super::ColumnGroups;
use crate::board::{BoardView, ChipView, Node, Pin, Wire};
use crate::ui::alu::{flow::flow_depths, tests::view};
use std::cell::Cell;

fn reference<'a>(
    view: &'a BoardView,
    depth: &yog_script_native::YsGraphFlowDepths,
    placed: &dyn Fn(Node) -> Option<(f32, f32)>,
) -> Vec<Vec<&'a ChipView>> {
    (0..=depth.ys_Maximum())
        .map(|d| {
            view.chips
                .iter()
                .filter(|c| {
                    depth.ys_get_Item(i32::from(c.slot)) == d
                        && placed(Node::Chip(c.slot)).is_none()
                })
                .collect()
        })
        .collect()
}

fn direct<'a>(
    view: &'a BoardView,
    depth: &yog_script_native::YsGraphFlowDepths,
    placed: &dyn Fn(Node) -> Option<(f32, f32)>,
) -> Vec<Vec<&'a ChipView>> {
    let count = depth.ys_Maximum() as usize + 1;
    let mut groups = vec![Vec::new(); count];
    for chip in &view.chips {
        let group = depth.ys_get_Item(i32::from(chip.slot)) as usize;
        if let Some(column) = groups.get_mut(group)
            && placed(Node::Chip(chip.slot)).is_none()
        {
            column.push(chip);
        }
    }
    groups
}

fn graph(count: usize, layers: bool) -> BoardView {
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
    if layers {
        for pair in board.chips.windows(2) {
            board.wires.push(Wire {
                from: Pin::new(Node::Chip(pair[0].slot), "S"),
                to: Pin::new(Node::Chip(pair[1].slot), "A"),
            });
        }
    }
    board
}

#[test]
fn grouping_preserves_exact_borrowed_chip_order_including_duplicate_slots() {
    for count in [0, 1, 4, 16, 64, 256, 300] {
        for layers in [false, true] {
            let mut board = graph(count, layers);
            for reverse in [false, true] {
                if reverse {
                    board.chips.reverse();
                    board.wires.reverse();
                }
                let depths = flow_depths(&board);
                for modulus in [1, 3, 257] {
                    let placed = |n| match n {
                        Node::Chip(slot) if usize::from(slot) % modulus == 0 => Some((0.0, 0.0)),
                        _ => None,
                    };
                    let expected = reference(&board, &depths, &placed);
                    let calls = Cell::new(0);
                    let mut actual = ColumnGroups::new(&board, &depths, &|n| {
                        calls.set(calls.get() + 1);
                        placed(n)
                    });
                    assert_eq!(calls.get(), count);
                    assert_eq!(actual.len(), expected.len());
                    for (group, b) in expected.iter().enumerate() {
                        let a = actual.column_mut(group);
                        assert_eq!(a.len(), b.len());
                        assert!(a.iter().zip(b).all(|(a, b)| std::ptr::eq(*a, *b)));
                    }
                }
            }
        }
    }
}

#[test]
fn sorting_a_packed_column_cannot_reorder_neighbor_columns() {
    let mut board = graph(64, false);
    for rank in 4..board.chips.len() {
        board.wires.push(Wire {
            from: Pin::new(Node::Chip(board.chips[rank - 4].slot), "S"),
            to: Pin::new(Node::Chip(board.chips[rank].slot), "A"),
        });
    }
    let depths = flow_depths(&board);
    let placed = |_| None;
    let mut expected = reference(&board, &depths, &placed);
    assert_eq!(expected.len(), 16);
    let mut actual = ColumnGroups::new(&board, &depths, &placed);
    assert!(matches!(actual, ColumnGroups::Packed { .. }));
    for group in (0..actual.len()).step_by(2) {
        actual.column_mut(group).reverse();
        expected[group].reverse();
    }
    for (group, wanted) in expected.iter().enumerate() {
        assert!(
            actual
                .column_mut(group)
                .iter()
                .zip(wanted)
                .all(|(a, b)| std::ptr::eq(*a, *b))
        );
    }
}

#[test]
fn generated_ordered_index_accepts_variable_group_domains_and_restores_wire_defaults() {
    let mut index = yog_script_native::YsGraphWireIndex::new();
    index.ys_RebuildGroups(&[299, 0, -1, 299, 300, 11, 0], 300);
    assert_eq!((index.ys_Start(0), index.ys_End(0)), (0, 2));
    assert_eq!((index.ys_get_Item(0), index.ys_get_Item(1)), (1, 6));
    assert_eq!((index.ys_Start(299), index.ys_End(299)), (3, 5));
    assert_eq!((index.ys_get_Item(3), index.ys_get_Item(4)), (0, 3));
    index.ys_RebuildGroups(&[0, 1], 0);
    index.ys_RebuildGroups(&[0, 1, 0], 1);
    assert_eq!((index.ys_Start(0), index.ys_End(0)), (0, 2));
    assert_eq!(index.ys_get_Item(1), 2);
    index.ys_Rebuild(&[255, 0, 255]);
    assert_eq!((index.ys_Start(255), index.ys_End(255)), (1, 3));
    assert_eq!(index.ys_get_Item(2), 2);
}

#[test]
#[ignore = "local release-mode graph column grouping benchmark"]
fn column_grouping_benchmark() {
    use std::{hint::black_box, time::Instant};

    // Include dense columns, a flat board, and partial manual placement.
    for count in [4, 16, 64, 256] {
        for layers in [false, true] {
            let board = graph(count, layers);
            let depths = flow_depths(&board);
            let placed = |node| match node {
                Node::Chip(slot) if slot % 7 == 0 => Some((1.0, 1.0)),
                _ => None,
            };
            let old = reference(&board, &depths, &placed);
            let mut new = ColumnGroups::new(&board, &depths, &placed);
            assert_eq!(old.len(), new.len());
            for (i, column) in old.iter().enumerate() {
                assert_eq!(column.as_slice(), new.column_mut(i));
            }
            assert_eq!(old, direct(&board, &depths, &placed));
            let expected = old.iter().map(Vec::len).sum::<usize>();
            const N: usize = 2048;
            for sample in 0..7 {
                for step in 0..3 {
                    let path = (sample + step) % 3;
                    let start = Instant::now();
                    let mut sum = 0;
                    for _ in 0..N {
                        if path == 2 {
                            let mut groups =
                                ColumnGroups::new(black_box(&board), black_box(&depths), &placed);
                            sum += (0..groups.len())
                                .map(|i| black_box(groups.column_mut(i)).len())
                                .sum::<usize>();
                        } else {
                            let groups = if path == 0 {
                                reference(black_box(&board), black_box(&depths), &placed)
                            } else {
                                direct(black_box(&board), black_box(&depths), &placed)
                            };
                            sum += black_box(groups).iter().map(Vec::len).sum::<usize>();
                        }
                    }
                    assert_eq!(sum, expected * N);
                    eprintln!(
                        "{count} {layers} {} {:.3}",
                        ["scan", "direct", "packed"][path],
                        start.elapsed().as_nanos() as f64 / N as f64
                    );
                }
            }
        }
    }
}
