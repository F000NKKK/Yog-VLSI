// Only the benchmark adapts the two ABI surfaces; production invokes the
// generated service directly.
mod current {
    use yog_script_current::YsPendingInputs;
    pub(super) struct PendingInputs(YsPendingInputs);
    pub(super) struct InputFrames {
        pub transient: Vec<i32>,
        pub final_values: Vec<i32>,
    }
    impl PendingInputs {
        pub(super) fn new(ports: impl Iterator<Item = (u32, u8)>) -> Self {
            let mut state = YsPendingInputs::new();
            for (index, level) in ports {
                state.ys_Register(index, level);
            }
            Self(state)
        }
        pub(super) fn set(&mut self, port: u32, level: u8) {
            self.0.ys_Set(port, level);
        }
        pub(super) fn take(&mut self) -> InputFrames {
            let mut frames = InputFrames {
                transient: Vec::new(),
                final_values: Vec::new(),
            };
            self.0.ys_Take(
                |index, level| frames.transient.extend([index as i32, i32::from(level)]),
                |index, level| frames.final_values.extend([index as i32, i32::from(level)]),
            );
            frames
        }
    }
}
mod old;
use std::{hint::black_box, time::Instant};
macro_rules! run {
    ($module:ident,$n:expr,$order:expr,$changed:expr,$repeats:expr) => {{
        let mut pending = $module::PendingInputs::new((0..$n as u32).map(|p| (p, 0)));
        let start = Instant::now();
        let mut check = 0usize;
        for k in 0..$repeats {
            for &i in $order.iter().take($changed) {
                pending.set(black_box(i), black_box((k as u8) & 15));
                pending.set(black_box(i), black_box(0));
            }
            let frames = black_box(&mut pending).take();
            check += black_box(frames.transient.len() + frames.final_values.len());
        }
        (start.elapsed().as_nanos() as f64 / $repeats as f64, check)
    }};
}
fn exact_frames() {
    // Includes an arbitrary registration order, duplicates, unknown IDs,
    // unsigned high IDs, repeated values and changes across many frames.
    let ids = [4294967295, 5, 17, 0, 2147483648, 1024, 17];
    let entries = ids
        .into_iter()
        .enumerate()
        .map(|(i, id)| (id, (i * 37) as u8));
    let mut previous = old::PendingInputs::new(entries.clone());
    let mut current = current::PendingInputs::new(entries);
    let mut random = 0x5259_6f67u32;
    for _ in 0..2048 {
        for _ in 0..29 {
            random = random.wrapping_mul(1664525).wrapping_add(1013904223);
            let port = if random & 15 == 0 {
                9000
            } else {
                ids[((random >> 8) as usize) % ids.len()]
            };
            let level = (random >> 24) as u8;
            previous.set(port, level);
            current.set(port, level);
        }
        let a = previous.take();
        let b = current.take();
        assert_eq!(a.transient, b.transient);
        assert_eq!(a.final_values, b.final_values);
    }
    eprintln!("PASS 2048 exact paired transport frames");
}

fn order(n: usize, shuffled: bool) -> Vec<u32> {
    let mut ids: Vec<_> = (0..n as u32).collect();
    if shuffled {
        let mut random = 0x594f_4721u32;
        for i in (1..ids.len()).rev() {
            random = random.wrapping_mul(1664525).wrapping_add(1013904223);
            ids.swap(i, (random as usize) % (i + 1));
        }
    }
    ids
}

fn main() {
    exact_frames();
    assert_eq!(
        std::mem::size_of::<yog_script_native::YsPortInputState>(),
        4
    );
    assert_eq!(
        std::mem::size_of::<yog_script_current::YsPortInputState>(),
        8
    );
    for n in [1usize, 16, 128, 1024] {
        for shuffled in [false, true] {
            let order = order(n, shuffled);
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
                            run!(old, n, order, changed, repeats),
                            run!(current, n, order, changed, repeats),
                        )
                    } else {
                        let y = run!(current, n, order, changed, repeats);
                        let x = run!(old, n, order, changed, repeats);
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
                println!(
                    "{n} {changed} {} {:.2} {:.2}",
                    if shuffled { "shuffled" } else { "ascending" },
                    a[4],
                    b[4]
                );
            }
        }
    }
}
