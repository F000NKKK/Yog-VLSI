use std::cell::RefCell;
use yog_api::gfx_draw2d::{Canvas2D, ClippedCanvas};
use yog_api::ui::{Rect, Vec2};
use yog_script_native::YsGraphView;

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
