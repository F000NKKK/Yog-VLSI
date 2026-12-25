use super::*;
use crate::ui::alu::tests::view;

#[test]
fn borrowed_pointer_keeps_pan_layout_and_bus_intent() {
    let mut graph = Graph::new(None);
    assert!(!pointer(
        &mut graph,
        Pointer::Down { x: 4.0, y: 8.0 },
        (360.0, 220.0)
    ));
    let original = view();
    let mut graph = Graph::new(Some(original.clone()));
    assert!(pointer(
        &mut graph,
        Pointer::Down { x: 4.0, y: 8.0 },
        (360.0, 220.0)
    ));
    assert!(matches!(graph.drag, Drag::Pan { .. }));
    assert!(pointer(
        &mut graph,
        Pointer::Drag { x: 12.0, y: 4.0 },
        (360.0, 220.0)
    ));
    assert_eq!(graph.camera.pan, (8.0, -4.0));
    assert!(!pointer(
        &mut graph,
        Pointer::Move { x: 20.0, y: 16.0 },
        (360.0, 220.0)
    ));
    assert_eq!(graph.camera.pan, (16.0, 8.0));
    assert!(pointer(
        &mut graph,
        Pointer::Up { x: 20.0, y: 16.0 },
        (360.0, 220.0)
    ));
    assert!(matches!(graph.drag, Drag::None));
    assert!(!pointer(&mut graph, Pointer::Leave, (360.0, 220.0)));
    assert_eq!(graph.pointer, OFF_GRAPH);

    graph.drag = Drag::Node {
        node: Node::Chip(0),
        dx: 4.0,
        dy: 8.0,
    };
    pointer(
        &mut graph,
        Pointer::Drag { x: 50.0, y: 40.0 },
        (360.0, 220.0),
    );
    assert_eq!(graph.edits.moved.get(&Node::Chip(0)), Some(&(30.0, 24.0)));

    graph.drag = Drag::Rows { side: 2, top: 0.0 };
    pointer(
        &mut graph,
        Pointer::Drag { x: 1.0, y: 1000.0 },
        (360.0, 220.0),
    );
    assert_eq!(graph.edits.rows.get(&2), Some(&32));
    pointer(
        &mut graph,
        Pointer::Drag { x: 1.0, y: -100.0 },
        (360.0, 220.0),
    );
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
                        pointer(
                            black_box(&mut graph),
                            Pointer::Move { x, y },
                            (360.0, 220.0),
                        )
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

#[test]
fn dragging_existing_wire_moves_once_and_wrong_direction_cancels() {
    use crate::board::Pin;
    let mut snapshot = view();
    let from = Pin::new(Node::In, "N");
    let old = Pin::new(Node::Chip(0), "A");
    let destination = Pin::new(Node::Chip(0), "B");
    let wire = Wire {
        from: from.clone(),
        to: old.clone(),
    };
    snapshot.wires.push(wire.clone());
    let mut graph = Graph::new(Some(snapshot));
    graph.layout = super::super::layout::layout(
        graph.view.as_ref().unwrap(),
        &graph.edits,
        360.0,
        graph.camera,
        &|s| s.len() as f32 * 6.0,
    );
    let start = graph.layout.pin(&old, false).unwrap().clone();
    let end = graph.layout.pin(&destination, false).unwrap().clone();
    let wrong = graph
        .layout
        .pin(&Pin::new(Node::Chip(0), "S"), true)
        .unwrap()
        .clone();
    let chip = graph
        .layout
        .nodes
        .iter()
        .find(|node| node.node == Node::Chip(0))
        .unwrap();
    let body = (chip.x + chip.w / 2.0, chip.y + chip.h / 2.0);
    let mut sent = Vec::new();
    for (x, y) in [
        (wrong.x, wrong.y),
        (start.x, start.y),
        (-1.0, 0.0),
        body,
        (end.x, end.y),
    ] {
        assert!(pointer_with(
            &mut graph,
            Pointer::Down {
                x: start.x,
                y: start.y
            },
            (360.0, 220.0),
            |_| panic!("unexpected send")
        ));
        assert!(matches!(
            graph.drag,
            Drag::FromSource {
                lifted: Some(_),
                ..
            }
        ));
        assert!(pointer_with(
            &mut graph,
            Pointer::Drag { x, y },
            (360.0, 220.0),
            |_| panic!("unexpected send")
        ));
        assert!(pointer_with(
            &mut graph,
            Pointer::Up { x, y },
            (360.0, 220.0),
            |request| sent.push(yog_api::yog_data::to_bytes(request))
        ));
        if (x, y) != (end.x, end.y) {
            assert_eq!(
                graph.view.as_ref().unwrap().wires,
                std::slice::from_ref(&wire)
            );
            assert!(sent.is_empty());
        }
    }
    assert_eq!(sent.len(), 1);
    let request = yog_api::yog_data::read_bytes::<Request>(&sent[0]).unwrap();
    assert!(
        matches!(request, Request::Reconnect { from: source, old_to, to, .. } if source == from && old_to == old && to == destination)
    );
    assert_eq!(
        graph.view.as_ref().unwrap().wires,
        [Wire {
            from,
            to: destination
        }]
    );
}
