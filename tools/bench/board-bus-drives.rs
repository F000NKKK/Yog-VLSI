// Compile the actual generated Yog Script model and world adapter with rustc -O.
// Host-side delta preparation only: no Minecraft, Pipes IPC or game-FPS claim.
use std::collections::HashMap;
use std::hint::black_box;
use std::time::Instant;

extern crate self as yog_script_native;
mod generated {
    include!(env!("VLSI_BOARD_BUS_GENERATED"));
}
pub use generated::YsBoardBusDriveState;

type Drive = (u8, u8, u8);

mod board {
    const SIDES: [&str; 6] = ["N", "S", "E", "W", "U", "D"];
    mod bus_drives {
        include!(env!("VLSI_BOARD_BUS_ADAPTER"));
    }
    pub(super) struct Candidate(bus_drives::BoardBusDrives);
    impl Candidate {
        pub(super) fn new() -> Self {
            Self(bus_drives::BoardBusDrives::default())
        }
        pub(super) fn frame(&mut self, input: &[super::Drive], mut emit: impl FnMut(u8, u8, u8)) {
            for &(side, channel, level) in input {
                self.0.stage(side, channel, level);
            }
            self.0.commit(&mut emit);
        }
    }
}

#[derive(Default)]
struct Baseline(HashMap<(u8, u8), u8>);

impl Baseline {
    fn frame(&mut self, input: &[Drive], mut emit: impl FnMut(u8, u8, u8)) {
        // Verbatim original map/delta ordering, with world calls replaced
        // by the same emit closure used for the candidate.
        let mut now = HashMap::new();
        for &(side, channel, level) in input {
            now.insert((side, channel), level);
        }
        for (&(side, ch), &level) in &now {
            if self.0.get(&(side, ch)) != Some(&level) {
                emit(side, ch, level);
            }
        }
        for &(side, ch) in self.0.keys().filter(|k| !now.contains_key(k)) {
            emit(side, ch, 0);
        }
        self.0 = now;
    }
}

#[cfg(count_alloc)]
mod counts {
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::sync::atomic::{AtomicUsize, Ordering};
    pub static ALLOCS: AtomicUsize = AtomicUsize::new(0);
    pub static LIVE_BYTES: AtomicUsize = AtomicUsize::new(0);
    pub struct Count;
    #[global_allocator]
    static ALLOCATOR: Count = Count;
    unsafe impl GlobalAlloc for Count {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            ALLOCS.fetch_add(1, Ordering::Relaxed);
            // SAFETY: forward exactly the caller's allocator layout.
            let ptr = unsafe { System.alloc(layout) };
            if !ptr.is_null() {
                LIVE_BYTES.fetch_add(layout.size(), Ordering::Relaxed);
            }
            ptr
        }
        unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
            LIVE_BYTES.fetch_sub(layout.size(), Ordering::Relaxed);
            // SAFETY: forward the original pointer and layout unchanged.
            unsafe { System.dealloc(ptr, layout) }
        }
        unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
            ALLOCS.fetch_add(1, Ordering::Relaxed);
            // SAFETY: forward the original pointer, layout and requested size.
            let ptr = unsafe { System.realloc(ptr, layout, size) };
            if !ptr.is_null() {
                LIVE_BYTES.fetch_add(size, Ordering::Relaxed);
                LIVE_BYTES.fetch_sub(layout.size(), Ordering::Relaxed);
            }
            ptr
        }
    }
}

fn batch(
    mut frame: impl FnMut(&[Drive], &mut dyn FnMut(u8, u8, u8)),
    inputs: [&[Drive]; 2],
    repetitions: usize,
) -> (f64, u64) {
    let mut digest = 0u64;
    let start = Instant::now();
    for i in 0..repetitions {
        frame(black_box(inputs[i % 2]), &mut |s, c, v| {
            digest = digest.wrapping_add(black_box(
                u64::from(s) * 65536 + u64::from(c) * 256 + u64::from(v) + 1,
            ));
        });
    }
    (
        start.elapsed().as_secs_f64() * 1e9 / repetitions as f64,
        black_box(digest),
    )
}

#[cfg(not(count_alloc))]
fn median(mut values: Vec<f64>) -> f64 {
    values.sort_by(f64::total_cmp);
    values[values.len() / 2]
}

#[cfg(count_alloc)]
fn retained_bytes(input: &[Drive]) -> usize {
    use counts::LIVE_BYTES;
    use std::sync::atomic::Ordering;
    let before = LIVE_BYTES.load(Ordering::Relaxed);
    let mut model = board::Candidate::new();
    model.frame(input, |_, _, _| {});
    model.frame(input, |_, _, _| {});
    let retained = LIVE_BYTES.load(Ordering::Relaxed) - before;
    drop(model);
    assert_eq!(LIVE_BYTES.load(Ordering::Relaxed), before);
    retained
}

fn main() {
    for n in [0, 1, 16, 128, 256, 1536] {
        let a: Vec<_> = (0..n)
            .map(|i| ((i / 256) as u8, i as u8, (i % 16) as u8))
            .collect();
        let b: Vec<_> = a.iter().map(|&(s, c, v)| (s, c, 15 - v)).collect();
        #[cfg(count_alloc)]
        println!("retained n={n} bytes={}", retained_bytes(&a));
        for changing in [false, true] {
            let inputs = [&a[..], if changing { &b[..] } else { &a[..] }];
            let reps = (262144 / n.max(1)).max(256);
            let mut old = Baseline::default();
            let mut new = board::Candidate::new();
            for _ in 0..2 {
                let x = batch(|i, e| old.frame(i, e), inputs, reps);
                let y = batch(|i, e| new.frame(i, e), inputs, reps);
                assert_eq!(x.1, y.1);
            }
            #[cfg(count_alloc)]
            {
                use counts::ALLOCS;
                use std::sync::atomic::Ordering;
                let before = ALLOCS.load(Ordering::Relaxed);
                let x = batch(|i, e| old.frame(i, e), inputs, reps);
                let middle = ALLOCS.load(Ordering::Relaxed);
                let y = batch(|i, e| new.frame(i, e), inputs, reps);
                let end = ALLOCS.load(Ordering::Relaxed);
                assert_eq!(x.1, y.1);
                println!(
                    "alloc n={n} changing={changing} rounds={reps} old={} new={}",
                    middle - before,
                    end - middle
                );
            }
            #[cfg(not(count_alloc))]
            {
                let mut xs = Vec::new();
                let mut ys = Vec::new();
                for k in 0..9 {
                    let (x, y) = if k % 2 == 0 {
                        (
                            batch(|i, e| old.frame(i, e), inputs, reps),
                            batch(|i, e| new.frame(i, e), inputs, reps),
                        )
                    } else {
                        let y = batch(|i, e| new.frame(i, e), inputs, reps);
                        let x = batch(|i, e| old.frame(i, e), inputs, reps);
                        (x, y)
                    };
                    assert_eq!(x.1, y.1);
                    xs.push(x.0);
                    ys.push(y.0);
                }
                println!(
                    "ns n={n} changing={changing} old={:.2} new={:.2}",
                    median(xs),
                    median(ys)
                );
            }
        }
    }
}
