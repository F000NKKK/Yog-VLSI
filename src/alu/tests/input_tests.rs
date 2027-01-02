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
    assert_eq!(
        (graph.camera.ys_Pan().x, graph.camera.ys_Pan().y),
        (8.0, -4.0)
    );
    assert!(!pointer(
        &mut graph,
        Pointer::Move { x: 20.0, y: 16.0 },
        (360.0, 220.0)
    ));
    assert_eq!(
        (graph.camera.ys_Pan().x, graph.camera.ys_Pan().y),
        (16.0, 8.0)
    );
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

    graph.drag = Drag::Rows {
        side: 2,
        start_rows: 3,
        grabbed_world_y: 0.0,
        prior_rows: None,
    };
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
    match request(
        &graph,
        alu,
        Drag::Rows {
            side: 2,
            start_rows: 3,
            grabbed_world_y: 0.0,
            prior_rows: None,
        },
        None,
    )
    .unwrap()
    {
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
    let start = graph.layout.pin(&old, false).unwrap().ys_Position();
    let end = graph.layout.pin(&destination, false).unwrap().ys_Position();
    let wrong = graph
        .layout
        .pin(&Pin::new(Node::Chip(0), "S"), true)
        .unwrap()
        .ys_Position();
    let chip = graph
        .layout
        .ys_Nodes()
        .iter()
        .find(|node| super::super::layout::node_from_key(node.ys_Key()) == Node::Chip(0))
        .unwrap();
    let body = (
        chip.ys_Geometry().ys_Origin().x + chip.ys_Geometry().ys_Size().x / 2.0,
        chip.ys_Geometry().ys_Origin().y + chip.ys_Geometry().ys_Size().y / 2.0,
    );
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

#[test]
fn a_grabbed_bus_keeps_rows_under_the_pointer_and_resolves_the_release() {
    let mut graph = Graph::new(Some(view()));
    graph.camera = Camera::ys_Default().ys_Zoomed(Camera::k_MinimumZoom, graph_point((0.0, 0.0)));
    graph.layout = super::super::layout::layout(
        graph.view.as_ref().unwrap(),
        &graph.edits,
        360.0,
        graph.camera,
        &|s| s.len() as f32 * 6.0,
    );
    let bus = graph
        .layout
        .ys_Nodes()
        .iter()
        .find(|n| super::super::layout::node_from_key(n.ys_Key()) == Node::Bus(2))
        .unwrap();
    let x = bus.ys_Geometry().ys_Origin().x + bus.ys_Geometry().ys_Size().x / 2.0;
    // At minimum zoom the hit tolerance and grip height span more than
    // half a row. The former absolute-height calculation lost one row.
    let y = bus.ys_Geometry().ys_Origin().y + bus.ys_Geometry().ys_Size().y
        - YsGraphBusLayout::k_GripHeight * bus.ys_Geometry().ys_Scale()
        - 0.9;
    let legacy = ((y
        - bus.ys_Geometry().ys_Origin().y
        - (super::super::HEAD + 2.0 + YsGraphBusLayout::k_GripHeight)
            * bus.ys_Geometry().ys_Scale())
        / (super::super::ROW * bus.ys_Geometry().ys_Scale()))
    .round();
    assert_eq!(legacy, 2.0);
    let mut sent = Vec::new();
    let size = (360.0, 220.0);
    pointer_with(&mut graph, Pointer::Down { x, y }, size, |r| {
        sent.push(r.clone())
    });
    assert!(matches!(graph.drag, Drag::Rows { start_rows: 3, .. }));
    pointer_with(&mut graph, Pointer::Drag { x, y }, size, |r| {
        sent.push(r.clone())
    });
    assert!(!graph.edits.rows.contains_key(&2));
    // Zoom around the same pointer without moving its world coordinate.
    graph.camera = graph.camera.ys_Zoomed(2.0, graph_point((x, y)));
    pointer_with(&mut graph, Pointer::Drag { x, y }, size, |r| {
        sent.push(r.clone())
    });
    assert!(!graph.edits.rows.contains_key(&2));
    let end = y + 2.0 * super::super::ROW * graph.camera.ys_Zoom();
    pointer_with(&mut graph, Pointer::Up { x, y: end }, size, |r| {
        sent.push(r.clone())
    });
    assert!(matches!(
        sent.as_slice(),
        [Request::BusRows {
            side: 2,
            rows: 5,
            ..
        }]
    ));
    assert_eq!(graph.edits.rows.get(&2), Some(&5));
    assert!(matches!(graph.drag, Drag::None));
}

#[test]
fn resize_uses_the_current_bus_limit_and_does_not_create_phantom_channels() {
    use yog_script_native::YsGraphBusLayout;
    // Every legal row count for a representative bus matches the original
    // static world-space geometry exactly; extreme and NaN motion is safe.
    for channels in [0, 1, 32, 256, u16::MAX] {
        for rows in [0, 1, 3, channels, u16::MAX] {
            let geometry = YsGraphBusLayout::new(i32::from(rows), i32::from(channels));
            let expected = if channels == 0 {
                0
            } else {
                rows.clamp(1, channels)
            };
            assert_eq!(geometry.ys_Rows(), i32::from(expected));
            assert_eq!(
                geometry.ys_Height().to_bits(),
                (super::super::HEAD
                    + f32::from(expected) * super::super::ROW
                    + 2.0
                    + YsGraphBusLayout::k_GripHeight)
                    .to_bits()
            );
            assert_eq!(geometry.ys_Resize(100.0, 100.0), i32::from(expected));
            assert_eq!(geometry.ys_Resize(100.0, f32::NAN), i32::from(expected));
            assert_eq!(
                geometry.ys_Resize(100.0, f32::INFINITY),
                i32::from(channels)
            );
            assert_eq!(
                geometry.ys_Resize(100.0, f32::NEG_INFINITY),
                i32::from(channels != 0)
            );
        }
    }
    let mut snapshot = view();
    snapshot.buses[0].channels = 0;
    let empty = super::super::layout::layout(
        &snapshot,
        &super::super::Edits::default(),
        360.0,
        Camera::ys_Default(),
        &|s| s.len() as f32 * 6.0,
    );
    assert!(
        !empty
            .ys_Contacts()
            .iter()
            .any(|pin| super::super::layout::node_from_key(pin.ys_Key()) == Node::Bus(2))
    );
    let mut graph = Graph::new(Some(view()));
    graph.drag = Drag::Rows {
        side: 2,
        start_rows: 3,
        grabbed_world_y: 100.0,
        prior_rows: None,
    };
    graph.view.as_mut().unwrap().buses[0].channels = 2;
    let mut sent = Vec::new();
    pointer_with(
        &mut graph,
        Pointer::Up { x: 8.0, y: 200.0 },
        (360.0, 220.0),
        |r| sent.push(r.clone()),
    );
    assert!(matches!(
        sent.as_slice(),
        [Request::BusRows {
            side: 2,
            rows: 2,
            ..
        }]
    ));
    graph.drag = Drag::Rows {
        side: 2,
        start_rows: 2,
        grabbed_world_y: 100.0,
        prior_rows: None,
    };
    graph.view.as_mut().unwrap().buses.clear();
    sent.clear();
    pointer_with(
        &mut graph,
        Pointer::Up { x: 8.0, y: 200.0 },
        (360.0, 220.0),
        |r| sent.push(r.clone()),
    );
    assert!(sent.is_empty());
    assert!(!graph.edits.rows.contains_key(&2));
}

#[test]
fn canceling_a_resize_does_not_restore_an_acknowledged_or_overwrite_a_remote_row() {
    let mut graph = Graph::new(Some(view()));
    graph.edits.rows.insert(2, 5);
    graph.drag = Drag::Rows {
        side: 2,
        start_rows: 5,
        grabbed_world_y: 100.0,
        prior_rows: Some(5),
    };
    let mut echoed = view();
    echoed.buses[0].rows = 5;
    graph.take(echoed);
    let mut remote = view();
    remote.buses[0].rows = 7;
    graph.take(remote);
    let mut sent = Vec::new();
    pointer_with(
        &mut graph,
        Pointer::Drag { x: 8.0, y: 120.0 },
        (360.0, 220.0),
        |r| sent.push(r.clone()),
    );
    pointer_with(
        &mut graph,
        Pointer::Up { x: 8.0, y: 100.0 },
        (360.0, 220.0),
        |r| sent.push(r.clone()),
    );
    assert!(sent.is_empty());
    assert!(!graph.edits.rows.contains_key(&2));
    assert_eq!(graph.view.as_ref().unwrap().buses[0].rows, 7);
    graph.edits.rows.insert(2, 5);
    graph.drag = Drag::Rows {
        side: 2,
        start_rows: 5,
        grabbed_world_y: 100.0,
        prior_rows: Some(5),
    };
    pointer_with(
        &mut graph,
        Pointer::Up { x: 8.0, y: 100.0 },
        (360.0, 220.0),
        |r| sent.push(r.clone()),
    );
    assert!(sent.is_empty());
    assert_eq!(graph.edits.rows.get(&2), Some(&5));
}

#[test]
fn overlapping_grips_skip_removed_and_empty_buses_using_current_board() {
    use yog_script_native::{YsGraphNode, YsGraphNodeGeometry};
    let mut board = view();
    let mut empty = board.buses[0].clone();
    empty.index = 3;
    empty.channels = 0;
    board.buses.push(empty);
    let mut graph = Graph::new(Some(board));
    let geometry = YsGraphNodeGeometry::new(
        graph_point((10.0, 10.0)),
        graph_point((40.0, 30.0)),
        10.0,
        1.0,
    );
    let mut nodes = Vec::new();
    for side in [2, 3, 4] {
        let key = super::super::layout::node_key(Node::Bus(side));
        nodes.push(YsGraphNode::new(
            key,
            geometry,
            String::new(),
            true,
            Vec::new(),
        ));
    }
    graph.layout = super::super::Layout::new(0.0, nodes, Vec::new());
    let at = (30.0, 38.0);
    let current = graph.view.as_ref().unwrap();
    assert!(matches!(
        pressed(&graph, current, at.0, at.1),
        Drag::Rows {
            side: 2,
            start_rows: 1,
            ..
        }
    ));

    // A formerly empty bus becomes available without a new layout pass.
    graph.view.as_mut().unwrap().buses[1].channels = 8;
    let current = graph.view.as_ref().unwrap();
    assert!(matches!(
        pressed(&graph, current, at.0, at.1),
        Drag::Rows {
            side: 3,
            start_rows: 1,
            ..
        }
    ));

    // Remove every bus without painting: a stale grip is not a drag target.
    graph.view.as_mut().unwrap().buses.clear();
    let current = graph.view.as_ref().unwrap();
    assert!(matches!(
        pressed(&graph, current, at.0, at.1),
        Drag::Pan { .. }
    ));
}
