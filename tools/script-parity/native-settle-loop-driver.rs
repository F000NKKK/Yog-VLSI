include!("settle-loop-generated.rs");
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::atomic::{AtomicUsize, Ordering};
struct CountAlloc;
static COUNT: AtomicUsize = AtomicUsize::new(0);
// SAFETY: allocation layout, pointer and lifetime rules are unchanged;
// every operation delegates directly to System and only counts calls.
unsafe impl GlobalAlloc for CountAlloc {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        COUNT.fetch_add(1, Ordering::Relaxed);
        unsafe { System.alloc(l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        COUNT.fetch_add(1, Ordering::Relaxed);
        unsafe { System.realloc(p, l, n) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe { System.dealloc(p, l) }
    }
}
#[global_allocator]
static ALLOC: CountAlloc = CountAlloc;
fn main() {
    let count = COUNT.load(Ordering::Relaxed);
    let mut total = 0;
    for case in 0..131072 {
        let timer = Cell::new(3i64 + (case % 253) as i64);
        let steps = Cell::new(0);
        let skip = Cell::new(0);
        let captures = Cell::new(0);
        let marked = Cell::new(false);
        let initial = timer.get();
        let traced = case % 2 == 0;
        let actual = std::hint::black_box(YsSimulationSettleLoop::new(u32::MAX, false, traced))
            .ys_Run(
                || {
                    captures.set(captures.get() + 1);
                    YsCircuitFingerprint::new(i64::MIN ^ timer.get(), i64::MIN)
                },
                || {
                    steps.set(steps.get() + 1);
                    timer.set((timer.get() - 1).max(0));
                },
                || marked.set(true),
                || true,
                || timer.get(),
                |k| {
                    skip.set(skip.get() + k);
                    timer.set(timer.get() - k);
                },
            );
        assert_eq!(actual, initial + 1);
        assert!(marked.get());
        assert_eq!(timer.get(), 0);
        assert_eq!(steps.get() + skip.get(), actual);
        if traced {
            assert_eq!(skip.get(), 0);
            assert_eq!(captures.get(), steps.get() + 1);
        } else {
            assert_eq!(steps.get(), 3);
            assert_eq!(skip.get(), initial - 2);
            assert_eq!(captures.get(), 5);
        }
        total += actual;
    }
    assert_eq!(COUNT.load(Ordering::Relaxed), count);
    println!("PASS: 131072 loops / {total} steps, 0 allocations or reallocations");
}
