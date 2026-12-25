use std::collections::HashMap;

use super::flow::flow_depths;
use super::tests::view;
use crate::board::{BoardView, Node, Pin, Wire};

fn reference(view: &BoardView) -> HashMap<u8, usize> {
    let mut depths: HashMap<u8, usize> = view.chips.iter().map(|chip| (chip.slot, 0)).collect();
    for _ in 0..view.chips.len() {
        let mut changed = false;
        for wire in &view.wires {
            if let (Node::Chip(from), Node::Chip(to)) = (wire.from.node, wire.to.node)
                && from != to
            {
                let candidate = depths.get(&from).copied().unwrap_or(0) + 1;
                if let Some(depth) = depths.get_mut(&to)
                    && *depth < candidate
                    && candidate < view.chips.len()
                {
                    *depth = candidate;
                    changed = true;
                }
            }
        }
        if !changed {
            break;
        }
    }
    depths
}

fn verify(view: &BoardView) {
    let expected = reference(view);
    let actual = flow_depths(view);
    assert_eq!(
        actual.ys_Maximum(),
        expected.values().copied().max().unwrap_or(0) as i32
    );
    for slot in 0..=u8::MAX {
        assert_eq!(
            actual.ys_get_Item(i32::from(slot)),
            expected.get(&slot).map_or(-1, |depth| *depth as i32),
            "slot {slot}"
        );
    }
}

fn wire(from: Node, to: Node) -> Wire {
    Wire {
        from: Pin::new(from, "S"),
        to: Pin::new(to, "A"),
    }
}

#[test]
fn generated_depths_preserve_order_missing_slots_cycles_and_duplicate_chips() {
    let mut graph = view();
    let prototype = graph.chips[0].clone();
    let mut random = 0x97b1_12de_u32;
    for count in [0, 1, 4, 16, 64, 256] {
        for case in 0..24 {
            graph.chips = (0..count)
                .map(|index| {
                    let mut chip = prototype.clone();
                    chip.slot = (index * 17 + case * 3) as u8;
                    chip
                })
                .collect();
            if case % 3 == 0 && !graph.chips.is_empty() {
                graph.chips.push(graph.chips[0].clone());
            }
            graph.wires.clear();
            for pair in graph.chips.windows(2) {
                graph
                    .wires
                    .push(wire(Node::Chip(pair[0].slot), Node::Chip(pair[1].slot)));
            }
            if let (Some(first), Some(last)) = (graph.chips.first(), graph.chips.last()) {
                graph
                    .wires
                    .push(wire(Node::Chip(last.slot), Node::Chip(first.slot)));
                graph
                    .wires
                    .push(wire(Node::Chip(first.slot), Node::Chip(first.slot)));
                graph.wires.push(wire(Node::In, Node::Chip(first.slot)));
                graph.wires.push(wire(Node::Chip(last.slot), Node::Out));
            }
            for _ in 0..count * 3 {
                random = random.wrapping_mul(1664525).wrapping_add(1013904223);
                let from = (random >> 24) as u8;
                random = random.wrapping_mul(1664525).wrapping_add(1013904223);
                let to = (random >> 24) as u8;
                graph.wires.push(wire(Node::Chip(from), Node::Chip(to)));
            }
            verify(&graph);
            graph.wires.reverse();
            verify(&graph);
        }
    }
}

#[test]
fn generated_model_resets_previous_depths_when_board_changes() {
    let mut depths = yog_script_native::YsGraphFlowDepths::new();
    depths.ys_Calculate(&[2, 7, 255], &[2, 7, 7, 255]);
    assert_eq!(depths.ys_Maximum(), 2);
    assert_eq!(depths.ys_get_Item(255), 2);
    depths.ys_Calculate(&[255], &[]);
    assert_eq!(depths.ys_Maximum(), 0);
    assert_eq!(depths.ys_get_Item(2), -1);
    assert_eq!(depths.ys_get_Item(255), 0);
    depths.ys_Calculate(&[], &[]);
    assert_eq!(depths.ys_get_Item(255), -1);
}

#[test]
#[ignore = "local release-mode graph depth benchmark"]
fn graph_depth_layout_benchmark() {
    use std::hint::black_box;
    use std::time::Instant;

    let prototype = view().chips[0].clone();
    for count in [4, 16, 64, 256] {
        let mut graph = view();
        graph.chips = (0..count)
            .map(|index| {
                let mut chip = prototype.clone();
                chip.slot = index as u8;
                chip
            })
            .collect();
        graph.wires = (1..count)
            .map(|index| wire(Node::Chip((index - 1) as u8), Node::Chip(index as u8)))
            .collect();
        verify(&graph);
        let expected = reference(&graph);
        let expected_sum = expected.values().sum::<usize>() + count - 1;
        let old = |graph: &BoardView| {
            let maximum = reference(graph).values().copied().max().unwrap_or(0);
            let depths = reference(graph);
            maximum
                + graph
                    .chips
                    .iter()
                    .map(|chip| depths[&chip.slot])
                    .sum::<usize>()
        };
        let new = |graph: &BoardView| {
            let depths = flow_depths(graph);
            depths.ys_Maximum() as usize
                + graph
                    .chips
                    .iter()
                    .map(|chip| depths.ys_get_Item(i32::from(chip.slot)) as usize)
                    .sum::<usize>()
        };
        let single = |graph: &BoardView| {
            let depths = reference(graph);
            depths.values().copied().max().unwrap_or(0)
                + graph
                    .chips
                    .iter()
                    .map(|chip| depths[&chip.slot])
                    .sum::<usize>()
        };
        assert_eq!(old(&graph), expected_sum);
        assert_eq!(new(&graph), expected_sum);
        assert_eq!(single(&graph), expected_sum);
        let paths = [
            ("old-twice", old as fn(&BoardView) -> usize),
            ("old-once", single),
            ("generated-once", new),
        ];
        const N: usize = 2048;
        for sweep in 0..18 {
            for turn in 0..3 {
                let (name, f) = paths[(sweep + turn) % paths.len()];
                let start = Instant::now();
                let mut sum = 0usize;
                for _ in 0..N {
                    sum += black_box(f(black_box(&graph)));
                }
                let ns = start.elapsed().as_nanos() as f64 / N as f64;
                assert_eq!(sum, expected_sum * N);
                eprintln!("{count} {name} {ns:.3}");
            }
        }
    }
}
