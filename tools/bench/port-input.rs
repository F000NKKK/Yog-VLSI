mod current;
mod old;
use std::{hint::black_box, time::Instant};
macro_rules! run {
    ($module:ident,$n:expr,$changed:expr,$repeats:expr) => {{
        let mut pending = $module::PendingInputs::new((0..$n as u32).map(|p| (p, 0)));
        let start = Instant::now();
        let mut check = 0usize;
        for k in 0..$repeats {
            for i in 0..$changed as u32 {
                pending.set(black_box(i), black_box((k as u8) & 15));
                pending.set(black_box(i), black_box(0));
            }
            let frames = black_box(&mut pending).take();
            check += black_box(frames.transient.len() + frames.final_values.len());
        }
        (start.elapsed().as_nanos() as f64 / $repeats as f64, check)
    }};
}
fn main() {
    assert_eq!(
        std::mem::size_of::<yog_script_native::YsPortInputState>(),
        4
    );
    for n in [1usize, 16, 128, 1024] {
        for changed in [0, n.div_ceil(4), n]
            .into_iter()
            .take(if n == 1 { 2 } else { 3 })
        {
            let repeats = (262144 / n).max(256);
            let mut a = vec![];
            let mut b = vec![];
            for k in 0..11 {
                let (x, y) = if k % 2 == 0 {
                    (
                        run!(old, n, changed, repeats),
                        run!(current, n, changed, repeats),
                    )
                } else {
                    let y = run!(current, n, changed, repeats);
                    let x = run!(old, n, changed, repeats);
                    (x, y)
                };
                assert_eq!(x.1, y.1);
                if k >= 2 {
                    a.push(x.0);
                    b.push(y.0)
                }
            }
            a.sort_by(f64::total_cmp);
            b.sort_by(f64::total_cmp);
            println!("{n} {changed} {:.2} {:.2}", a[4], b[4]);
        }
    }
}
