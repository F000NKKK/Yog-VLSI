use super::connections::Connections;
use super::tests::view;
use crate::board::{Node, Pin, Wire};

#[test]
fn generated_ranges_preserve_wire_order_and_non_chip_endpoints() {
    let mut graph = view();
    let mut random = 0x53a1_8814_u32;
    for count in [0, 1, 16, 256, 4096] {
        graph.wires.clear();
        for rank in 0..count {
            random = random.wrapping_mul(1664525).wrapping_add(1013904223);
            let from = if rank % 7 == 0 {
                Node::In
            } else {
                Node::Chip((random >> 24) as u8)
            };
            random = random.wrapping_mul(1664525).wrapping_add(1013904223);
            let to = if rank % 5 == 0 {
                Node::Out
            } else {
                Node::Chip((random >> 24) as u8)
            };
            graph.wires.push(Wire {
                from: Pin::new(from, format!("source{rank}")),
                to: Pin::new(to, format!("target{rank}")),
            });
        }
        let connections = Connections::new(&graph);
        for slot in 0..=u8::MAX {
            let node = Node::Chip(slot);
            let incoming: Vec<_> = graph.wires.iter().filter(|w| w.to.node == node).collect();
            let outgoing: Vec<_> = graph.wires.iter().filter(|w| w.from.node == node).collect();
            assert!(connections.incoming(slot).eq(incoming));
            assert!(connections.outgoing(slot).eq(outgoing));
        }
    }
}

#[test]
fn generated_index_rebuild_discards_old_ranges_and_ignores_invalid_slots() {
    let mut index = yog_script_native::YsGraphWireIndex::new();
    index.ys_Rebuild(&[255, -1, 0, 255, 256, -2, 0]);
    assert_eq!(index.ys_Start(0), 0);
    assert_eq!(index.ys_End(0), 2);
    assert_eq!(index.ys_get_Item(0), 2);
    assert_eq!(index.ys_get_Item(1), 6);
    assert_eq!(index.ys_Start(255), 2);
    assert_eq!(index.ys_End(255), 4);
    assert_eq!(index.ys_get_Item(2), 0);
    assert_eq!(index.ys_get_Item(3), 3);
    index.ys_Rebuild(&[-1, 17, -1]);
    assert_eq!(index.ys_End(0), 0);
    assert_eq!(index.ys_Start(17), 0);
    assert_eq!(index.ys_End(17), 1);
    assert_eq!(index.ys_get_Item(0), 1);
    assert_eq!(index.ys_Start(255), 1);
    index.ys_Rebuild(&[]);
    assert_eq!(index.ys_End(255), 0);
}

fn scan(graph: &crate::board::BoardView) -> usize {
    let mut total = 0;
    for _ in 0..3 {
        for chip in &graph.chips {
            let node = Node::Chip(chip.slot);
            for wire in graph.wires.iter().filter(|w| w.to.node == node) {
                total += wire.from.name.len();
            }
            for wire in graph.wires.iter().filter(|w| w.from.node == node) {
                total += wire.to.name.len();
            }
        }
    }
    total
}

fn indexed(graph: &crate::board::BoardView) -> usize {
    let index = Connections::new(graph);
    let mut total = 0;
    for _ in 0..3 {
        for chip in &graph.chips {
            for wire in index.incoming(chip.slot) {
                total += wire.from.name.len();
            }
            for wire in index.outgoing(chip.slot) {
                total += wire.to.name.len();
            }
        }
    }
    total
}

fn benchmark_graph(count: usize) -> crate::board::BoardView {
    let mut graph = view();
    let prototype = graph.chips[0].clone();
    graph.chips = (0..count)
        .map(|slot| {
            let mut chip = prototype.clone();
            chip.slot = slot as u8;
            chip
        })
        .collect();
    for rank in 0..count * 4 {
        let from = Node::Chip((rank % count) as u8);
        let to = Node::Chip(((rank * 7 + 1) % count) as u8);
        graph.wires.push(Wire {
            from: Pin::new(from, "S"),
            to: Pin::new(to, "A"),
        });
    }
    graph
}

#[test]
#[ignore = "local release-mode graph wire index benchmark"]
fn graph_wire_index_benchmark() {
    use std::hint::black_box;
    use std::time::Instant;

    for count in [1, 4, 16, 64, 256] {
        let graph = benchmark_graph(count);
        let expected = scan(&graph);
        assert_eq!(indexed(&graph), expected);
        let paths = [
            ("scan", scan as fn(&crate::board::BoardView) -> usize),
            ("indexed", indexed),
        ];
        let iterations = if count >= 64 { 128 } else { 2048 };
        for sweep in 0..18 {
            for turn in 0..2 {
                let (name, f) = paths[(sweep + turn) % paths.len()];
                let start = Instant::now();
                let mut sum = 0;
                for _ in 0..iterations {
                    sum += black_box(f(black_box(&graph)));
                }
                assert_eq!(sum, expected * iterations);
                eprintln!(
                    "{count} {name} {:.3}",
                    start.elapsed().as_nanos() as f64 / iterations as f64
                );
            }
        }
    }
}
