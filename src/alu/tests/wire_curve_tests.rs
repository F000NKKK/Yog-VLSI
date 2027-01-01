use super::YsGraphWireCurve;
use yog_api::graphics::Vec2;

pub(super) fn reference(
    x1: f32,
    y1: f32,
    x2: f32,
    y2: f32,
) -> (usize, impl Fn(usize) -> (f32, f32)) {
    let pull = if x2 >= x1 {
        ((x2 - x1) / 2.0).clamp(6.0, 60.0)
    } else {
        ((x1 - x2) / 2.0).clamp(30.0, 80.0)
    };
    let (cx1, cx2) = (x1 + pull, x2 - pull);
    let len = pull * 2.0 + (x2 - x1).abs() + (y2 - y1).abs();
    let steps = len.clamp(8.0, 2000.0) as usize;
    (steps, move |k| {
        let t = k as f32 / steps as f32;
        let u = 1.0 - t;
        let (a, b, c, d) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
        (
            a * x1 + b * cx1 + c * cx2 + d * x2,
            a * y1 + b * y1 + c * y2 + d * y2,
        )
    })
}

fn same(a: f32, b: f32) {
    if b.is_nan() {
        assert!(a.is_nan());
    } else {
        assert_eq!(a.to_bits(), b.to_bits());
    }
}

#[test]
fn generated_wire_curve_matches_each_original_canvas_sample() {
    // Includes reversed, vertical, very long, and zero-length wires.
    for x1 in [-1000.0, -0.0, 0.0, 10.0, 100.0, 5000.0] {
        for x2 in [-1000.0, -0.0, 0.0, 10.0, 100.0, 5000.0] {
            for y1 in [-50.0, 0.0, 100.0] {
                for y2 in [-50.0, 0.0, 100.0] {
                    let model = YsGraphWireCurve::new(Vec2::new(x1, y1), Vec2::new(x2, y2));
                    let trace = model.ys_Resolve();
                    let (steps, sample) = reference(x1, y1, x2, y2);
                    assert_eq!(trace.ys_Steps(), steps as i32);
                    for i in 0..=steps {
                        let point = model.ys_Sample(trace, i as i32);
                        let (x, y) = sample(i);
                        same(point.x, x);
                        same(point.y, y);
                    }
                }
            }
        }
    }
}

#[test]
fn generated_wire_stroke_visits_exact_original_rectangles() {
    for x1 in [-1000.0, -0.0, 0.0, 10.0, 100.0, 5000.0] {
        for x2 in [-1000.0, -0.0, 0.0, 10.0, 100.0, 5000.0] {
            for y1 in [-50.0, 0.0, 100.0] {
                for y2 in [-50.0, 0.0, 100.0] {
                    let model = YsGraphWireCurve::new(Vec2::new(x1, y1), Vec2::new(x2, y2));
                    let (steps, sample) = reference(x1, y1, x2, y2);
                    for width in [1.5, 3.0] {
                        let h = width / 2.0;
                        let mut count = 0;
                        model.ys_VisitStroke(width, |min, max| {
                            let (x, y) = sample(count);
                            same(min.x, x - h);
                            same(min.y, y - h);
                            same(max.x, x + h);
                            same(max.y, y + h);
                            count += 1;
                        });
                        assert_eq!(count, steps + 1);
                    }
                }
            }
        }
    }
}
