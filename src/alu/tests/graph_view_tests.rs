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
    let view = YsGraphView::new(0xff101214, 0xff232629);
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
    let view = YsGraphView::new(0xff101214, 0xff232629);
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
    let view = YsGraphView::new(0xff101214, 0xff232629);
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
