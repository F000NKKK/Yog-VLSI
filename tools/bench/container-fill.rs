use std::{hint::black_box, time::Instant};

#[inline(never)]
fn old(slots: &[(u8, u8)]) -> u8 {
    let (mut sum, mut count, mut any) = (0.0f32, 0usize, false);
    for &(n, max) in slots {
        count += 1;
        if n > 0 {
            any = true;
            sum += n as f32 / max as f32;
        }
    }
    if !any || count == 0 {
        0
    } else {
        (1.0 + sum / count as f32 * 14.0).floor() as u8
    }
}

#[inline(never)]
fn new(slots: &[(u8, u8)]) -> u8 {
    let mut fill = yog_script_native::YsContainerFill::new(0.0, 0);
    for &(n, max) in slots {
        fill = if n > 0 {
            fill.ys_AddFilled(i32::from(n), i32::from(max))
        } else {
            fill.ys_AddEmpty()
        };
    }
    fill.ys_Signal(15).floor() as u8
}

fn measure(slots: &[(u8, u8)], f: fn(&[(u8, u8)]) -> u8) -> f64 {
    let now = Instant::now();
    for _ in 0..262_144 {
        black_box(f(black_box(slots)));
    }
    now.elapsed().as_nanos() as f64 / 262_144.0
}

fn main() {
    for size in [5, 27, 54, 510] {
        let slots: Vec<_> = (0..size)
            .map(|i| {
                (
                    if i % 4 == 0 { 0 } else { (i % 64) as u8 },
                    [1, 16, 64][i % 3],
                )
            })
            .collect();
        assert_eq!(old(&slots), new(&slots));
        let (mut before, mut after) = (Vec::new(), Vec::new());
        for round in 0..9 {
            for legacy in [round % 2 == 0, round % 2 != 0] {
                if legacy {
                    before.push(measure(&slots, old));
                } else {
                    after.push(measure(&slots, new));
                }
            }
        }
        before.sort_by(f64::total_cmp);
        after.sort_by(f64::total_cmp);
        println!(
            "{size} slots: {:.3} -> {:.3} ns/operation",
            before[4], after[4]
        );
    }
}
