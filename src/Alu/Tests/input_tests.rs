use super::*;
use crate::ui::alu::tests::view;

#[test]
fn borrowed_pointer_keeps_pan_layout_and_bus_intent() {
    let mut graph = Graph::new(None);
    assert!(!pointer(&mut graph, Pointer::Down { x: 4.0, y: 8.0 }));
    let original = view();
    let mut graph = Graph::new(Some(original.clone()));
    assert!(pointer(&mut graph, Pointer::Down { x: 4.0, y: 8.0 }));
    assert!(matches!(graph.drag, Drag::Pan { .. }));
    assert!(pointer(&mut graph, Pointer::Drag { x: 12.0, y: 4.0 }));
    assert_eq!(graph.camera.pan, (8.0, -4.0));
    assert!(!pointer(&mut graph, Pointer::Move { x: 20.0, y: 16.0 }));
    assert_eq!(graph.camera.pan, (16.0, 8.0));
    assert!(pointer(&mut graph, Pointer::Up { x: 20.0, y: 16.0 }));
    assert!(matches!(graph.drag, Drag::None));
    assert!(!pointer(&mut graph, Pointer::Leave));
    assert_eq!(graph.pointer, OFF_GRAPH);

    graph.drag = Drag::Node {
        node: Node::Chip(0),
        dx: 4.0,
        dy: 8.0,
    };
    pointer(&mut graph, Pointer::Drag { x: 50.0, y: 40.0 });
    assert_eq!(graph.edits.moved.get(&Node::Chip(0)), Some(&(30.0, 24.0)));

    graph.drag = Drag::Rows { side: 2, top: 0.0 };
    pointer(&mut graph, Pointer::Drag { x: 1.0, y: 1000.0 });
    assert_eq!(graph.edits.rows.get(&2), Some(&32));
    pointer(&mut graph, Pointer::Drag { x: 1.0, y: -100.0 });
    assert_eq!(graph.edits.rows.get(&2), Some(&1));
    let alu = &graph.view.as_ref().unwrap().alu;
    match request(&graph, alu, Drag::Rows { side: 2, top: 0.0 }, None).unwrap() {
        Request::BusRows {
            alu: sent,
            side,
            rows,
        } => {
            assert_eq!(sent, *alu);
            assert_eq!((side, rows), (2, 1));
        }
        other => panic!("wrong bus request {other:?}"),
    }
    assert_eq!(graph.view.as_ref(), Some(&original));
}

/// The historical no-drag move cloned a whole BoardView just to update
/// the pointer. The explicit clone below models that source shape.
fn cloned_move(graph: &mut Graph, x: f32, y: f32) -> bool {
    let Some(view) = graph.view.clone() else {
        return false;
    };
    std::hint::black_box(&view);
    graph.pointer = (x, y);
    false
}

#[test]
#[ignore = "local release ALU pointer benchmark"]
fn pointer_snapshot_benchmark() {
    use std::{hint::black_box, time::Instant};

    for (count, iterations) in [(16, 16_384), (256, 2_048), (4096, 256)] {
        let mut board = view();
        for index in 0..count {
            let from = crate::board::Pin::new(Node::Bus(2), format!("source{index}"));
            let to = crate::board::Pin::new(Node::Chip(0), format!("sink{index}"));
            board.levels.push((from.clone(), 15));
            board.wires.push(Wire { from, to });
        }
        let mut graph = Graph::new(Some(board));
        let mut old = Vec::new();
        let mut new = Vec::new();
        for round in 0..9 {
            let mut measure = |legacy: bool| {
                let start = Instant::now();
                for index in 0..iterations {
                    let x = black_box(index as f32);
                    let y = black_box(-x);
                    let consumed = if legacy {
                        cloned_move(black_box(&mut graph), x, y)
                    } else {
                        pointer(black_box(&mut graph), Pointer::Move { x, y })
                    };
                    assert!(!black_box(consumed));
                }
                black_box(graph.pointer);
                start.elapsed().as_nanos() as f64 / f64::from(iterations)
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
            "{count} wires: old {:.2} ns, borrowed {:.2} ns",
            old[4], new[4]
        );
    }
}
