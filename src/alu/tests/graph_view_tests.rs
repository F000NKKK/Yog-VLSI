use std::cell::RefCell;
use yog_api::gfx_draw2d::{Canvas2D, ClippedCanvas};
use yog_api::ui::{Rect, Vec2};
use yog_script_native::{YsGraphCamera, YsGraphView, YsGraphWireCurve};

type Fill = (Vec2, Vec2, u32);
#[derive(Default)]
struct Recorder(RefCell<Vec<Fill>>);

impl Canvas2D for Recorder {
    fn fill(&self, min: Vec2, max: Vec2, color: u32) {
        self.0.borrow_mut().push((min, max, color));
    }

    fn measure(&self, _: &str) -> f32 {
        unreachable!("graph primitives don't measure text")
    }

    fn text(&self, _: &str, _: Vec2, _: f32, _: u32) {
        unreachable!("graph primitives don't draw text")
    }
}

// Baseline from the old native panel and dot, with independent clipping.
fn previous(target: &Recorder, bounds: Rect, min: Vec2, max: Vec2, color: u32, hollow: bool) {
    let fill = |x0: f32, y0: f32, x1: f32, y1: f32, color| {
        let (x0, y0, x1, y1) = (
            x0.max(bounds.x),
            y0.max(bounds.y),
            x1.min(bounds.right()),
            y1.min(bounds.bottom()),
        );
        if x1 > x0 && y1 > y0 {
            target.fill(Vec2::new(x0, y0), Vec2::new(x1, y1), color);
        }
    };
    let (x0, y0, x1, y1) = (min.x, min.y, max.x, max.y);
    fill(x0 + 1.0, y0, x1 - 1.0, y1, color);
    fill(x0, y0 + 1.0, x0 + 1.0, y1 - 1.0, color);
    fill(x1 - 1.0, y0 + 1.0, x1, y1 - 1.0, color);
    let rim = 0xff101214;
    let background = 0xff232629;
    let (x, y) = (min.x, min.y);
    fill(x - 1.5, y - 2.5, x + 1.5, y + 2.5, rim);
    fill(x - 2.5, y - 1.5, x + 2.5, y + 1.5, rim);
    fill(x - 1.0, y - 2.0, x + 1.0, y + 2.0, color);
    fill(x - 2.0, y - 1.0, x + 2.0, y + 1.0, color);
    if hollow {
        fill(x - 0.75, y - 0.75, x + 0.75, y + 0.75, background);
    }
}

#[test]
fn graph_view_preserves_panel_pin_order_and_viewport_clipping() {
    let view = YsGraphView::new(0xff101214, 0xff232629, 0xff3d444b, 0x60000000);
    for x in -16..16 {
        for y in -8..8 {
            let at = Vec2::new(x as f32 * 0.875, y as f32 * 1.125);
            let max = at + Vec2::new(8.125, 6.75);
            let bounds = Rect::from_edges(-8.0, -6.0, 9.0, 7.0);
            let color = 0xff331200 | (x + 16) as u32;
            for hollow in [false, true] {
                let before = Recorder::default();
                let after = Recorder::default();
                previous(&before, bounds, at, max, color, hollow);
                let canvas = ClippedCanvas::new(&after, bounds, 8.0);
                view.ys_Panel(&canvas, at, max, color);
                view.ys_Pin(&canvas, at, color, hollow);
                assert_eq!(
                    before.0.into_inner(),
                    after.0.into_inner(),
                    "{x}, {y}, hollow={hollow}"
                );
            }
        }
    }
}

#[test]
fn graph_view_streams_wire_and_glow_with_original_clipping() {
    let view = YsGraphView::new(0xff101214, 0xff232629, 0xff3d444b, 0x60000000);
    let bounds = Rect::from_edges(-120.0, -70.0, 130.0, 110.0);
    for x1 in [-1000.0, -0.0, 0.0, 10.0, 100.0, 5000.0] {
        for x2 in [-1000.0, -0.0, 0.0, 10.0, 100.0, 5000.0] {
            for y1 in [-50.0, 0.0, 100.0] {
                for y2 in [-50.0, 0.0, 100.0] {
                    let before = Recorder::default();
                    let after = Recorder::default();
                    let canvas = ClippedCanvas::new(&after, bounds, 8.0);
                    let curve = YsGraphWireCurve::new(Vec2::new(x1, y1), Vec2::new(x2, y2));
                    let (steps, sample) = super::wire_curve_tests::reference(x1, y1, x2, y2);
                    for (width, color) in [(3.0f32, 0x38ff4040), (1.5, 0xffff4040)] {
                        let half = width / 2.0;
                        for step in 0..=steps {
                            let (x, y) = sample(step);
                            let min = Vec2::new((x - half).max(bounds.x), (y - half).max(bounds.y));
                            let max = Vec2::new(
                                (x + half).min(bounds.right()),
                                (y + half).min(bounds.bottom()),
                            );
                            if max.x > min.x && max.y > min.y {
                                before.fill(min, max, color);
                            }
                        }
                        view.ys_Wire(&canvas, &curve, width, color);
                    }
                    assert_eq!(
                        before.0.into_inner(),
                        after.0.into_inner(),
                        "{x1}, {y1} -> {x2}, {y2}"
                    );
                }
            }
        }
    }
}

#[test]
fn graph_view_streams_grid_with_original_order_and_zoom_threshold() {
    let view = YsGraphView::new(0xff101214, 0xff232629, 0xff3d444b, 0x60000000);
    for zoom in [0.4f32, 0.59, 0.6, 0.75, 1.0, 1.5, 2.0, 3.0] {
        for pan_x in [-100.25f32, -6.0, -0.0, 25.75] {
            for pan_y in [-90.5f32, -1.0, 0.0, 90.75] {
                for origin in [Vec2::new(-15.25, -5.25), Vec2::new(12.125, 19.5)] {
                    let bounds =
                        Rect::from_edges(origin.x, origin.y, origin.x + 97.25, origin.y + 61.75);
                    let end = Vec2::new(bounds.right(), bounds.bottom());
                    let before = Recorder::default();
                    let after = Recorder::default();
                    let color = 0xff26332c;
                    let step = zoom * 10.0;
                    if step >= 6.0 {
                        let shift = |v: f32| {
                            let n = v % step;
                            if n < 0.0 {
                                n + step
                            } else {
                                n
                            }
                        };
                        let mut x = origin.x + shift(pan_x);
                        while x < end.x {
                            let mut y = origin.y + shift(pan_y);
                            while y < end.y {
                                before.fill(
                                    Vec2::new(x, y),
                                    Vec2::new((x + 1.0).min(end.x), (y + 1.0).min(end.y)),
                                    color,
                                );
                                y += step;
                            }
                            x += step;
                        }
                    }
                    let c = ClippedCanvas::new(&after, bounds, 8.0);
                    view.ys_Grid(
                        &c,
                        YsGraphCamera::new(zoom, Vec2::new(pan_x, pan_y)),
                        origin,
                        end,
                        color,
                    );
                    assert_eq!(
                        before.0.into_inner(),
                        after.0.into_inner(),
                        "zoom={zoom}, pan=({pan_x}, {pan_y}), origin={origin:?}"
                    );
                }
            }
        }
    }
}

#[derive(Debug, PartialEq)]
enum Draw {
    Fill(Vec2, Vec2, u32),
    Text(String, Vec2, f32, u32),
}

#[derive(Default)]
struct NodeRecorder(RefCell<Vec<Draw>>);

impl Canvas2D for NodeRecorder {
    fn fill(&self, min: Vec2, max: Vec2, color: u32) {
        self.0.borrow_mut().push(Draw::Fill(min, max, color));
    }
    fn measure(&self, text: &str) -> f32 {
        text.chars().count() as f32 * 6.0
    }
    fn text(&self, text: &str, at: Vec2, scale: f32, color: u32) {
        self.0
            .borrow_mut()
            .push(Draw::Text(text.to_owned(), at, scale, color));
    }
}

#[test]
fn graph_view_node_frame_title_and_grip_match_native_painter() {
    use yog_script_native::{YsGraphBusLayout, YsGraphNodeGeometry};
    let (background, border, shadow) = (0xff232629, 0xff3d444b, 0x60000000);
    let view = YsGraphView::new(0xff101214, background, border, shadow);
    let bounds = Rect::from_edges(-18.5, -12.25, 45.125, 53.75);
    for zoom in [0.35f32, 0.6, 0.75, 1.0, 1.3, 2.25] {
        for x in [-35.0f32, -12.5, 0.0, 10.25, 43.0] {
            for y in [-35.0f32, -10.125, 0.0, 28.5, 51.0] {
                for head in [
                    0xff2e5e8cu32,
                    0xff6b3232,
                    0xff2f6f45,
                    0xff8a5a22,
                    0x700103fe,
                ] {
                    let before = NodeRecorder::default();
                    let after = NodeRecorder::default();
                    let old = ClippedCanvas::new(&before, bounds, 8.0);
                    let new = ClippedCanvas::new(&after, bounds, 8.0);
                    let size = Vec2::new(42.25 * zoom, 33.25 * zoom);
                    let header = 12.5 * zoom;
                    let geometry = YsGraphNodeGeometry::new(Vec2::new(x, y), size, header, zoom);
                    let panel = |x0: f32, y0: f32, x1: f32, y1: f32, color| {
                        old.fill(Vec2::new(x0 + 1.0, y0), Vec2::new(x1 - 1.0, y1), color);
                        old.fill(
                            Vec2::new(x0, y0 + 1.0),
                            Vec2::new(x0 + 1.0, y1 - 1.0),
                            color,
                        );
                        old.fill(
                            Vec2::new(x1 - 1.0, y0 + 1.0),
                            Vec2::new(x1, y1 - 1.0),
                            color,
                        );
                    };
                    let d = 2.0 * zoom;
                    panel(x + d, y + d, x + size.x + d, y + size.y + d, shadow);
                    panel(x, y, x + size.x, y + size.y, border);
                    old.fill(
                        Vec2::new(x + 1.0, y + 1.0),
                        Vec2::new(x + size.x - 1.0, y + size.y - 1.0),
                        background,
                    );
                    old.fill(
                        Vec2::new(x + 1.0, y + 1.0),
                        Vec2::new(x + size.x - 1.0, y + header - zoom),
                        head,
                    );
                    let [a, r, g, b] = head.to_be_bytes();
                    let shade = |v: u8| (u32::from(v) * 3 / 4) as u8;
                    old.fill(
                        Vec2::new(x + 1.0, y + header - zoom),
                        Vec2::new(x + size.x - 1.0, y + header),
                        u32::from_be_bytes([a, shade(r), shade(g), shade(b)]),
                    );
                    old.text(
                        "ALU / CPU",
                        Vec2::new(x + 3.0 * zoom, y + 2.0 * zoom),
                        zoom,
                        0xffffffff,
                    );
                    let gy = y + size.y - YsGraphBusLayout::k_GripHeight * zoom;
                    old.fill(
                        Vec2::new(x + size.x * (1.0 / 3.0), gy + zoom),
                        Vec2::new(x + size.x * (2.0 / 3.0), gy + 2.0 * zoom),
                        head,
                    );
                    view.ys_NodeFrame(&new, &geometry, head);
                    view.ys_NodeTitle(&new, &geometry, "ALU / CPU", 0xffffffff);
                    view.ys_BusGrip(&new, &geometry, head);
                    assert_eq!(
                        before.0.into_inner(),
                        after.0.into_inner(),
                        "{x}, {y}, zoom={zoom}, head={head:#x}"
                    );
                }
            }
        }
    }
}

#[test]
fn graph_view_borrows_owned_labels_preserving_order_and_clipping() {
    use yog_script_native::{YsGraphLabel, YsGraphNode, YsGraphNodeGeometry};
    for zoom in [0.35f32, 0.6, 0.75, 1.0, 1.3, 2.25] {
        for x in [-35.0f32, -12.5, 0.0, 10.25, 43.0] {
            for y in [-35.0f32, -10.125, 0.0, 28.5, 51.0] {
                let bounds = Rect::from_edges(x, y, x + 65.125, y + 53.75);
                let before = NodeRecorder::default();
                let after = NodeRecorder::default();
                let old = ClippedCanvas::new(&before, bounds, 8.0);
                let new = ClippedCanvas::new(&after, bounds, 8.0);
                let cases = [
                    ("", -3.0f32, -2.0f32, 0xffff_ffff),
                    ("Input", -15.0, 1.0, 0xffa0_a0a0),
                    ("Выход", 11.25, 10.0, 0xffffffff),
                    ("日本語", 35.25, 25.0, 0xff1111aa),
                    ("end", 59.0, 40.0, 0xff775544),
                    ("hidden", 65.0, 55.0, 0xff334455),
                ];
                let labels: Vec<_> = cases
                    .iter()
                    .map(|(text, x, y, color)| {
                        YsGraphLabel::new((*text).to_owned(), Vec2::new(*x, *y), *color)
                    })
                    .collect();
                for (text, x, y, color) in cases {
                    old.text(text, old.at(Vec2::new(x, y)), zoom, color);
                }
                let node = YsGraphNode::new(
                    0,
                    YsGraphNodeGeometry::new(Vec2::new(0.0, 0.0), Vec2::new(1.0, 1.0), 1.0, zoom),
                    String::new(),
                    true,
                    labels,
                );
                node.ys_PaintLabels(&new, new.at(Vec2::new(0.0, 0.0)), zoom);
                assert_eq!(
                    before.0.into_inner(),
                    after.0.into_inner(),
                    "zoom={zoom} viewport=({x},{y})"
                );
            }
        }
    }
}

#[test]
fn graph_view_paints_owned_nodes_in_original_order_with_current_resources() {
    use crate::res::Colors;
    use yog_script_native::{YsGraphLabel, YsGraphNode, YsGraphNodeGeometry};
    let view = YsGraphView::new(
        Colors::ALU_PIN_RIM,
        Colors::ALU_NODE,
        Colors::ALU_BORDER,
        Colors::ALU_SHADOW,
    );
    for zoom in [0.35f32, 1.0, 2.25] {
        for bounds in [
            Rect::from_edges(-18.5, -12.25, 45.125, 53.75),
            Rect::from_edges(5.0, 8.0, 180.0, 120.0),
        ] {
            let before = NodeRecorder::default();
            let after = NodeRecorder::default();
            let old = ClippedCanvas::new(&before, bounds, 8.0);
            let new = ClippedCanvas::new(&after, bounds, 8.0);
            let mut nodes = Vec::new();
            for (key, awake, head) in [
                (0, true, Colors::ALU_HEAD_IN),
                (1, true, Colors::ALU_HEAD_OUT),
                (2, true, Colors::ALU_HEAD_CHIP),
                (257, false, Colors::ALU_HEAD_SLEEPING),
                (258, true, Colors::ALU_HEAD_BUS),
                (513, true, Colors::ALU_HEAD_BUS),
            ] {
                let origin = Vec2::new(2.0 + nodes.len() as f32 * 6.5, 3.0);
                let geometry = YsGraphNodeGeometry::new(
                    origin,
                    Vec2::new(42.25 * zoom, 33.25 * zoom),
                    12.5 * zoom,
                    zoom,
                );
                let title = format!("Node {key} / тест");
                let position = origin + Vec2::new(4.0, 17.0);
                let labels = vec![YsGraphLabel::new(
                    "Label 😀".into(),
                    position,
                    Colors::ALU_TEXT,
                )];
                let absolute = geometry.ys_At(old.at(origin));
                view.ys_NodeFrame(&old, &absolute, head);
                view.ys_NodeTitle(
                    &old,
                    &absolute,
                    &title,
                    if awake {
                        Colors::ALU_TEXT
                    } else {
                        Colors::ALU_TEXT_DIM
                    },
                );
                old.text("Label 😀", old.at(position), zoom, Colors::ALU_TEXT);
                if key >= 258 {
                    view.ys_BusGrip(&old, &absolute, head);
                }
                nodes.push(YsGraphNode::new(key, geometry, title, awake, labels));
                assert_eq!(nodes.last().unwrap().ys_LabelCount(), 1);
            }
            view.ys_Nodes(&new, &nodes, new.at(Vec2::new(0.0, 0.0)));
            assert_eq!(before.0.into_inner(), after.0.into_inner());
        }
    }
}

#[test]
fn camera_fit_reads_owned_nodes_without_copying_and_matches_previous_extent() {
    use yog_script_native::{YsGraphNode, YsGraphNodeGeometry};
    let mut cases = 0;
    for width in [0.0f32, 10.0, 100.0, 1000.0, f32::NAN] {
        for height in [0.0f32, 10.0, 100.0, 1000.0, f32::NAN] {
            for count in [0usize, 1, 2, 9, 64, 256] {
                for seed in 0..8 {
                    let viewport = Vec2::new(width, height);
                    let nodes: Vec<_> = (0..count)
                        .map(|index| {
                            let x = if (index + seed) % 13 == 0 {
                                f32::NAN
                            } else {
                                ((index * 37 + seed * 17) % 1000) as f32 - 200.0
                            };
                            let y = if (index + seed) % 7 == 0 {
                                f32::NAN
                            } else {
                                ((index * 23 + seed * 67) % 1300) as f32 - 100.0
                            };
                            let geometry = YsGraphNodeGeometry::new(
                                Vec2::new(x, y),
                                Vec2::new(27.5, 43.25),
                                5.0,
                                1.0,
                            );
                            YsGraphNode::new(
                                index as i32,
                                geometry,
                                String::new(),
                                true,
                                Vec::new(),
                            )
                        })
                        .collect();
                    let right = nodes
                        .iter()
                        .map(|n| {
                            let g = n.ys_Geometry();
                            g.ys_Origin().x + g.ys_Size().x
                        })
                        .fold(width, f32::max)
                        + 4.0;
                    let bottom = nodes
                        .iter()
                        .map(|n| {
                            let g = n.ys_Geometry();
                            g.ys_Origin().y + g.ys_Size().y
                        })
                        .fold(height, f32::max)
                        + 4.0;
                    let expected = YsGraphCamera::ys_Fitted(viewport, Vec2::new(right, bottom));
                    let actual = YsGraphCamera::ys_FitNodes(viewport, &nodes);
                    assert!(
                        actual.ys_Zoom().to_bits() == expected.ys_Zoom().to_bits()
                            || actual.ys_Zoom().is_nan() && expected.ys_Zoom().is_nan()
                    );
                    assert_eq!(actual.ys_Pan(), expected.ys_Pan());
                    cases += 1;
                }
            }
        }
    }
    assert_eq!(cases, 1200);
}

#[test]
fn graph_pointer_selection_matches_original_reverse_order_and_drop_policy() {
    use yog_script_native::{YsGraphNode, YsGraphNodeGeometry};
    let mut cases = 0;
    for count in [0usize, 1, 2, 6, 32, 256] {
        for zoom in [0.4f32, 1.0, 3.0] {
            let nodes: Vec<_> = (0..count)
                .map(|index| {
                    let origin = Vec2::new(
                        (index % 7) as f32 * zoom * 3.0 - 4.0,
                        (index % 5) as f32 * zoom * 2.0 - 2.0,
                    );
                    let geometry = YsGraphNodeGeometry::new(
                        origin,
                        Vec2::new(12.0, 18.0) * zoom,
                        5.0 * zoom,
                        zoom,
                    );
                    YsGraphNode::new(index as i32, geometry, String::new(), true, Vec::new())
                })
                .collect();
            let layout = yog_script_native::YsGraphLayout::new(40.0, nodes, Vec::new());
            let nodes = layout.ys_Nodes();
            let viewport = Vec2::new(40.0, 30.0);
            for x in [
                -1.0f32,
                0.0,
                1.0,
                4.0,
                8.0,
                12.0,
                25.0,
                40.0,
                41.0,
                f32::NAN,
            ] {
                for y in [
                    -1.0f32,
                    0.0,
                    1.0,
                    3.0,
                    7.0,
                    12.0,
                    25.0,
                    30.0,
                    31.0,
                    f32::NAN,
                ] {
                    let point = Vec2::new(x, y);
                    let expected_header = nodes
                        .iter()
                        .rposition(|node| node.ys_Geometry().ys_ContainsHeader(point))
                        .map_or(-1, |i| i as i32);
                    assert_eq!(layout.ys_TopmostHeader(point), expected_header);
                    for has_pin in [true, false] {
                        let expected = x < 0.0
                            || y < 0.0
                            || x >= viewport.x
                            || y >= viewport.y
                            || (!has_pin
                                && nodes
                                    .iter()
                                    .any(|node| node.ys_Geometry().ys_Contains(point)));
                        assert_eq!(
                            layout.ys_RejectWireDrop(viewport, point, has_pin),
                            expected,
                            "count={count}, zoom={zoom}, point={point:?}, pin={has_pin}"
                        );
                        cases += 1;
                    }
                }
            }
        }
    }
    assert_eq!(cases, 3600);
}

#[test]
fn graph_signal_wire_preserves_all_levels_glow_and_preview_order() {
    use crate::res::Colors;
    use crate::vm::MAX_POWER;
    let view = YsGraphView::new(0xff101214, 0xff232629, 0xff3d444b, 0x60000000);
    let bounds = Rect::from_edges(-120.0, -70.0, 130.0, 110.0);
    let off = Colors::ALU_WIRE_OFF;
    let on = Colors::ALU_WIRE_ON;
    let old_color = |level: u8| {
        if level == 0 {
            return off;
        }
        let t = f32::from(level.min(MAX_POWER)) / f32::from(MAX_POWER);
        let k = 0.4 + (1.0 - 0.4) * t;
        let (off, on) = (off.to_be_bytes(), on.to_be_bytes());
        let mix = |i: usize| (f32::from(off[i]) + (f32::from(on[i]) - f32::from(off[i])) * k) as u8;
        u32::from_be_bytes([u8::MAX, mix(1), mix(2), mix(3)])
    };
    for (a, b) in [
        (Vec2::new(-200.0, -50.0), Vec2::new(160.0, 100.0)),
        (Vec2::new(0.0, 0.0), Vec2::new(0.0, 0.0)),
        (Vec2::new(70.0, 100.0), Vec2::new(-85.0, -80.0)),
        (Vec2::new(-0.0, 25.25), Vec2::new(20.0, -50.75)),
    ] {
        let curve = YsGraphWireCurve::new(a, b);
        for level in 0..=u8::MAX {
            let previous = Recorder::default();
            let current = Recorder::default();
            let before = ClippedCanvas::new(&previous, bounds, 8.0);
            let after = ClippedCanvas::new(&current, bounds, 8.0);
            if level > 0 {
                view.ys_Wire(&before, &curve, 3.0, Colors::ALU_WIRE_GLOW);
            }
            view.ys_Wire(&before, &curve, 1.5, old_color(level));
            view.ys_Wire(&before, &curve, 1.5, Colors::ALU_WIRE_NEW);
            view.ys_SignalWire(&after, &curve, level, MAX_POWER);
            view.ys_PreviewWire(&after, &curve);
            assert_eq!(
                previous.0.into_inner(),
                current.0.into_inner(),
                "level={level}, {a:?} -> {b:?}"
            );
        }
    }
}

#[test]
fn graph_bus_grip_selects_only_live_buses_in_reverse_painter_order() {
    use yog_script_native::{YsGraphBusLayout, YsGraphNode, YsGraphNodeGeometry, YsGraphPinRanges};
    let first = YsGraphPinRanges::k_PanelCount + YsGraphPinRanges::k_SlotCount;
    for scale in [0.4f32, 1.0, 3.0] {
        let nodes: Vec<_> = [first, first + 1, 0, first + 2, first + 3]
            .into_iter()
            .enumerate()
            .map(|(index, key)| {
                let origin = Vec2::new((index % 2) as f32 * scale, 0.0);
                let geometry = YsGraphNodeGeometry::new(
                    origin,
                    Vec2::new(12.0, 18.0) * scale,
                    5.0 * scale,
                    scale,
                );
                YsGraphNode::new(key, geometry, String::new(), true, Vec::new())
            })
            .collect();
        let layout = yog_script_native::YsGraphLayout::new(0.0, nodes, Vec::new());
        let nodes = layout.ys_Nodes();
        for mask in 0u32..16 {
            for x in [-1.0f32, 0.0, 2.0, 12.0, 13.0, 14.0, f32::NAN] {
                for y in [0.0f32, 13.0, 14.0, 17.0, 18.0, 19.0, 20.0, f32::NAN] {
                    let at = Vec2::new(x, y) * scale;
                    let mut expected_calls = Vec::new();
                    let expected = nodes
                        .iter()
                        .enumerate()
                        .rev()
                        .find_map(|(index, node)| {
                            let key = node.ys_Key();
                            if key < first
                                || !node
                                    .ys_Geometry()
                                    .ys_ContainsGrip(at, YsGraphBusLayout::k_GripHeight)
                            {
                                return None;
                            }
                            expected_calls.push(key);
                            (mask & (1 << (key - first)) != 0).then_some(index as i32)
                        })
                        .unwrap_or(-1);
                    let mut actual_calls = Vec::new();
                    let actual = layout.ys_TopmostBusGrip(at, |key| {
                        actual_calls.push(key);
                        mask & (1 << (key - first)) != 0
                    });
                    assert_eq!(
                        (actual, actual_calls),
                        (expected, expected_calls),
                        "scale={scale}, mask={mask}, at={at:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn graph_contacts_borrow_names_and_preserve_painter_and_lookup_order() {
    use crate::res::Colors;
    use yog_script_native::{YsGraphContact, YsGraphPinRanges};

    let view = YsGraphView::new(0xff101214, 0xff232629, 0xff3d444b, 0x60000000);
    let chip = YsGraphPinRanges::k_PanelCount;
    let bus = chip + YsGraphPinRanges::k_SlotCount;
    let contacts: Vec<_> = (0..256)
        .map(|i| {
            let key = [0, 1, chip, chip + 255, bus, bus + 255][i % 6];
            let name = format!("Контакт {i} Ω");
            let address = name.as_ptr();
            let contact = YsGraphContact::new(
                key,
                name,
                Vec2::new((i % 16) as f32 * 4.5, (i / 16) as f32 * 3.25),
                4.0,
                i % 2 == 0,
                i % 3 != 0,
            );
            assert_eq!(contact.ys_Name().as_ptr(), address);
            assert!(contact.ys_Matches(key, &format!("Контакт {i} Ω"), i % 2 == 0));
            assert!(!contact.ys_Matches(key, &format!("Контакт {i} Ω"), i % 2 != 0));
            contact
        })
        .collect();
    let bounds = Rect::from_edges(-12.0, -8.0, 71.0, 53.0);
    for offset in [
        Vec2::new(0.0, 0.0),
        Vec2::new(-8.75, -16.25),
        Vec2::new(30.0, 11.5),
    ] {
        for mask in [0, 1, 3, 7, 15, 255] {
            let before = Recorder::default();
            let after = Recorder::default();
            let old = ClippedCanvas::new(&before, bounds, 8.0);
            let current = ClippedCanvas::new(&after, bounds, 8.0);
            let mut expected = Vec::new();
            let actual = RefCell::new(Vec::new());
            for (i, p) in contacts.iter().enumerate() {
                let key = [0, 1, chip, chip + 255, bus, bus + 255][i % 6];
                let usable = i % 3 != 0;
                let hollow = usable && {
                    expected.push((i, false));
                    i & mask == 0
                };
                let color = if !usable {
                    Colors::ALU_TEXT_DIM
                } else if key == 0 || key >= bus && i % 2 == 0 {
                    Colors::PIN_OUTPUT
                } else if key == 1 || key >= bus {
                    Colors::PIN_INPUT
                } else {
                    expected.push((i, true));
                    0xff000000 | i as u32
                };
                view.ys_Pin(&old, offset + p.ys_Position(), color, hollow);
            }
            view.ys_Contacts(
                &current,
                &contacts,
                offset,
                |i| {
                    actual.borrow_mut().push((i as usize, false));
                    i as usize & mask != 0
                },
                |i| {
                    actual.borrow_mut().push((i as usize, true));
                    0xff000000 | i as u32
                },
            );
            assert_eq!(actual.into_inner(), expected);
            assert_eq!(after.0.into_inner(), before.0.into_inner());
        }
    }
}
