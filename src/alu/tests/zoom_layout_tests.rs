use super::*;
use crate::board::Wire;
use crate::ui::alu::tests::view;
use crate::ui::alu::{ZOOM_STEP, graph_coordinates, graph_point, input};
use yog_api::ui::Pointer;

struct TestCanvas;

impl Canvas2D for TestCanvas {
    fn fill(&self, _: Vec2, _: Vec2, _: u32) {}
    fn text(&self, _: &str, _: Vec2, _: f32, _: u32) {}
    fn measure(&self, text: &str) -> f32 {
        text.chars().count() as f32 * 6.0
    }
}

fn viewport(w: f32, h: f32) -> Rect {
    Rect {
        x: 13.0,
        y: 27.0,
        w,
        h,
    }
}

fn same_point(actual: (f32, f32), expected: (f32, f32)) {
    assert!(
        (actual.0 - expected.0).abs() < 0.003 && (actual.1 - expected.1).abs() < 0.003,
        "{actual:?} != {expected:?}",
    );
}

fn render(graph: &mut Graph, rect: Rect) {
    draw(&TestCanvas, graph, rect);
}

#[derive(Debug)]
struct WorldLayout {
    nodes: Vec<(Node, (f32, f32))>,
    pins: Vec<(Pin, bool, (f32, f32))>,
}

impl WorldLayout {
    fn capture(graph: &Graph) -> Self {
        Self {
            nodes: graph
                .layout
                .ys_Nodes()
                .iter()
                .map(|n| {
                    (
                        super::super::layout::node_from_key(n.ys_Key()),
                        graph_coordinates(graph.camera.ys_ToWorld(graph_point((
                            n.ys_Geometry().ys_Origin().x,
                            n.ys_Geometry().ys_Origin().y,
                        )))),
                    )
                })
                .collect(),
            pins: graph
                .layout
                .ys_Contacts()
                .iter()
                .map(|p| {
                    (
                        super::super::layout::contact_pin(p),
                        p.ys_Source(),
                        graph_coordinates(
                            graph
                                .camera
                                .ys_ToWorld(graph_point((p.ys_Position().x, p.ys_Position().y))),
                        ),
                    )
                })
                .collect(),
        }
    }

    fn assert_unchanged(&self, graph: &Graph) {
        assert_eq!(self.nodes.len(), graph.layout.ys_Nodes().len());
        assert_eq!(self.pins.len(), graph.layout.ys_Contacts().len());
        for (node, world) in &self.nodes {
            let at = graph
                .layout
                .ys_Nodes()
                .iter()
                .find(|n| &super::super::layout::node_from_key(n.ys_Key()) == node)
                .unwrap();
            same_point(
                graph_coordinates(graph.camera.ys_ToWorld(at.ys_Geometry().ys_Origin())),
                *world,
            );
        }
        for (pin, source, world) in &self.pins {
            let at = graph.layout.pin(pin, *source).unwrap();
            same_point(
                graph_coordinates(
                    graph
                        .camera
                        .ys_ToWorld(graph_point((at.ys_Position().x, at.ys_Position().y))),
                ),
                *world,
            );
        }
    }
}

fn zoom(graph: &mut Graph, rect: Rect, factor: f32, anchor: (f32, f32)) {
    let world = graph.camera.ys_ToWorld(graph_point(anchor));
    graph.camera = graph.camera.ys_Zoomed(factor, graph_point(anchor));
    render(graph, rect);
    same_point(graph_coordinates(graph.camera.ys_ToLocal(world)), anchor);
}

#[test]
fn automatic_columns_keep_world_positions_as_canvas_zooms_and_resizes() {
    let mut board = view();
    let mut second = board.chips[0].clone();
    second.slot = 1;
    board.chips.push(second);
    board.wires.push(Wire {
        from: Pin::new(Node::Chip(0), "S"),
        to: Pin::new(Node::Chip(1), "A"),
    });
    let mut graph = Graph::new(Some(board));
    let rect = viewport(460.0, 170.0);
    render(&mut graph, rect);
    let initial = WorldLayout::capture(&graph);

    for anchor in [(1.0, 1.0), (459.0, 1.0), (1.0, 169.0), (459.0, 169.0)] {
        for factor in [1.0 / ZOOM_STEP, ZOOM_STEP, 10.0, 0.01] {
            zoom(&mut graph, rect, factor, anchor);
            initial.assert_unchanged(&graph);
        }
    }
    // Changing viewport width is not a layout edit either.
    render(&mut graph, viewport(720.0, 250.0));
    initial.assert_unchanged(&graph);
    render(&mut graph, viewport(260.0, 130.0));
    initial.assert_unchanged(&graph);
}

#[test]
fn edge_nodes_stay_put_through_repeated_pointer_zoom_and_pan() {
    let mut board = view();
    board.layout = vec![
        (Node::In, (4.0, 4.0)),
        (Node::Out, (600.0, 4.0)),
        (Node::Chip(0), (4.0, 325.0)),
        (Node::Bus(2), (600.0, 285.0)),
    ];
    let rect = viewport(720.0, 400.0);
    let mut graph = Graph::new(Some(board));
    render(&mut graph, rect);
    let initial = WorldLayout::capture(&graph);
    for node in [Node::In, Node::Out, Node::Chip(0), Node::Bus(2)] {
        let start = graph
            .layout
            .ys_Nodes()
            .iter()
            .find(|n| super::super::layout::node_from_key(n.ys_Key()) == node)
            .unwrap();
        let title = (
            start.ys_Geometry().ys_Origin().x + start.ys_Geometry().ys_Size().x / 2.0,
            start.ys_Geometry().ys_Origin().y + start.ys_Geometry().ys_Header() / 2.0,
        );
        for _ in 0..32 {
            for factor in [ZOOM_STEP, 1.0 / ZOOM_STEP] {
                zoom(&mut graph, rect, factor, title);
                initial.assert_unchanged(&graph);
                assert_eq!(
                    graph
                        .layout
                        .header(title.0, title.1)
                        .map(|n| super::super::layout::node_from_key(n.ys_Key())),
                    Some(node)
                );
            }
        }
        let start = graph
            .layout
            .ys_Nodes()
            .iter()
            .find(|n| super::super::layout::node_from_key(n.ys_Key()) == node)
            .unwrap();
        same_point(
            (
                start.ys_Geometry().ys_Origin().x + start.ys_Geometry().ys_Size().x / 2.0,
                start.ys_Geometry().ys_Origin().y + start.ys_Geometry().ys_Header() / 2.0,
            ),
            title,
        );
    }

    // Actual pointer pan from empty space, then hit a projected source.
    let before = (graph.camera.ys_Pan().x, graph.camera.ys_Pan().y);
    assert!(input::pointer(
        &mut graph,
        Pointer::Down { x: 350.0, y: 200.0 },
        (rect.w, rect.h)
    ));
    assert!(matches!(graph.drag, Drag::Pan { .. }));
    assert!(input::pointer(
        &mut graph,
        Pointer::Drag { x: 390.0, y: 170.0 },
        (rect.w, rect.h)
    ));
    assert!(input::pointer(
        &mut graph,
        Pointer::Up { x: 390.0, y: 170.0 },
        (rect.w, rect.h)
    ));
    same_point(
        (graph.camera.ys_Pan().x, graph.camera.ys_Pan().y),
        (before.0 + 40.0, before.1 - 30.0),
    );
    render(&mut graph, rect);
    initial.assert_unchanged(&graph);

    let source = Pin::new(Node::Chip(0), "S");
    let at = graph.layout.pin(&source, true).unwrap();
    let at = (at.ys_Position().x, at.ys_Position().y);
    zoom(&mut graph, rect, 1.0 / ZOOM_STEP, at);
    initial.assert_unchanged(&graph);
    assert_eq!(
        graph
            .layout
            .hit(at.0, at.1)
            .map(|p| (super::super::layout::contact_pin(p), p.ys_Source())),
        Some((source, true))
    );
}

#[test]
fn initial_fit_and_world_layout_share_one_width() {
    let mut graph = Graph::new(Some(view()));
    let rect = viewport(460.0, 170.0);
    render(&mut graph, rect);
    let expected = layout(
        graph.view.as_ref().unwrap(),
        &graph.edits,
        rect.w,
        Camera::ys_Default(),
        &|t| TestCanvas.measure(t),
    );
    for n in expected.ys_Nodes() {
        let actual = graph
            .layout
            .ys_Nodes()
            .iter()
            .find(|a| {
                super::super::layout::node_from_key(a.ys_Key())
                    == super::super::layout::node_from_key(n.ys_Key())
            })
            .unwrap();
        same_point(
            graph_coordinates(graph.camera.ys_ToWorld(graph_point((
                actual.ys_Geometry().ys_Origin().x,
                actual.ys_Geometry().ys_Origin().y,
            )))),
            (n.ys_Geometry().ys_Origin().x, n.ys_Geometry().ys_Origin().y),
        );
    }
}
