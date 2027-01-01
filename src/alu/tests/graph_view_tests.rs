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
                            if n < 0.0 { n + step } else { n }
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
