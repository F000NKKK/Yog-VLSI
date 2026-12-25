#![allow(
    dead_code,
    non_snake_case,
    non_upper_case_globals,
    unused_parens,
    unused_mut
)]
use std::{hint::black_box, time::Instant};
include!("../../../obj/script-generated/rust/src/Alu/Models/GraphPoint.g.rs");
include!("../../../obj/script-generated/rust/src/Alu/Models/GraphWireTrace.g.rs");
include!("../../../obj/script-generated/rust/src/Alu/Models/GraphWireCurve.g.rs");
#[inline(never)]
fn reference((x1, y1, x2, y2): (f32, f32, f32, f32)) -> (usize, u32) {
    let pull = if x2 >= x1 {
        ((x2 - x1) / 2.).clamp(6., 60.)
    } else {
        ((x1 - x2) / 2.).clamp(30., 80.)
    };
    let (cx1, cx2) = (x1 + pull, x2 - pull);
    let steps = (pull * 2. + (x2 - x1).abs() + (y2 - y1).abs()).clamp(8., 2000.) as usize;
    let mut hash = 0u32;
    for k in 0..=steps {
        let t = k as f32 / steps as f32;
        let u = 1. - t;
        let (a, b, c, d) = (u * u * u, 3. * u * u * t, 3. * u * t * t, t * t * t);
        let p = (
            a * x1 + b * cx1 + c * cx2 + d * x2,
            a * y1 + b * y1 + c * y2 + d * y2,
        );
        hash = hash.wrapping_add(p.0.to_bits()).wrapping_add(p.1.to_bits());
    }
    (steps + 1, hash)
}
#[inline(never)]
fn generated((x1, y1, x2, y2): (f32, f32, f32, f32)) -> (usize, u32) {
    let curve = YsGraphWireCurve::new(x1, y1, x2, y2);
    let trace = curve.ys_Resolve();
    let steps = trace.ys_Steps();
    let mut hash = 0u32;
    for k in 0..=steps {
        let p = curve.ys_Sample(trace, k);
        hash = hash
            .wrapping_add(p.ys_X().to_bits())
            .wrapping_add(p.ys_Y().to_bits());
    }
    (steps as usize + 1, hash)
}
fn measure(f: fn((f32, f32, f32, f32)) -> (usize, u32), cases: &[(f32, f32, f32, f32)]) -> f64 {
    let start = Instant::now();
    let mut count = 0usize;
    for _ in 0..64 {
        for &p in cases {
            count += black_box(f(black_box(p))).0;
        }
    }
    start.elapsed().as_nanos() as f64 / count as f64
}
fn main() {
    let cases: Vec<_> = (0..128)
        .map(|i| {
            (
                i as f32 * 3.1,
                (i % 64) as f32,
                ((i * 13) % 500) as f32,
                ((i * 37) % 600) as f32,
            )
        })
        .collect();
    for &p in &cases {
        assert_eq!(reference(p), generated(p));
    }
    let mut old = Vec::new();
    let mut new = Vec::new();
    for run in 0..7 {
        let (a, b) = if run % 2 == 0 {
            (measure(reference, &cases), measure(generated, &cases))
        } else {
            let b = measure(generated, &cases);
            (measure(reference, &cases), b)
        };
        println!("{a:.3} {b:.3}");
        old.push(a);
        new.push(b);
    }
    old.sort_by(f64::total_cmp);
    new.sort_by(f64::total_cmp);
    println!("median {:.3} {:.3} ns/sample", old[3], new[3]);
}
