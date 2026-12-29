//! Test the actual native grid countdown against the former detached index list.
use super::inventory_snapshots::full_state;
use crate::vm::{BlockType, Facing, RedstoneVM};
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::hint::black_box;

thread_local! {
    static ALLOCATIONS: Cell<Option<usize>> = const { Cell::new(None) };
}

/// Only counts allocations on the test thread, and delegates memory ownership
/// unchanged to the system allocator.
struct CountAllocator;

// SAFETY: every allocation operation delegates the same parameters to System;
// counting touches only an allocation-free, non-dropping thread-local Cell.
unsafe impl GlobalAlloc for CountAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        count_allocation();
        // SAFETY: forwarded unchanged under GlobalAlloc's caller contract.
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        count_allocation();
        // SAFETY: forwarded unchanged under GlobalAlloc's caller contract.
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        count_allocation();
        // SAFETY: System owns the pointer, and the original layout is unchanged.
        unsafe { System.realloc(ptr, layout, size) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: System owns the pointer allocated with the original layout.
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: CountAllocator = CountAllocator;

fn count_allocation() {
    // TLS may be unavailable during thread teardown. Counting cannot unwind.
    let _ = ALLOCATIONS.try_with(|count| {
        if let Some(value) = count.get() {
            count.set(Some(value.saturating_add(1)));
        }
    });
}

pub(super) fn measured(run: impl FnOnce()) -> usize {
    struct Reset;
    impl Drop for Reset {
        fn drop(&mut self) {
            ALLOCATIONS.set(None);
        }
    }
    assert!(ALLOCATIONS.replace(Some(0)).is_none());
    let _reset = Reset;
    run();
    ALLOCATIONS.get().unwrap()
}

/// The exact old native operation, including visits to dropper cells in both
/// indexes, lazy layer materialisation, and the byte conversion of k.
pub(super) fn previous_count_down(vm: &mut RedstoneVM, k: u32) {
    let cells: Vec<u32> = vm.components.iter().chain(&vm.movers).copied().collect();
    for i in cells {
        let c = vm.get_mut(i);
        if c.timer > 0 {
            c.timer -= k as u8;
        }
    }
    vm.tick += u64::from(k);
}

fn fixture(count: u32) -> RedstoneVM {
    let mut vm = RedstoneVM::new(16);
    for n in 0..count {
        let (x, y, z) = vm.pos(n * 17);
        let block = match n % 4 {
            0 => BlockType::Repeater {
                delay_ticks: 2,
                facing: Facing::West,
            },
            1 => BlockType::Hopper {
                facing: Facing::Down,
            },
            2 => BlockType::Dropper {
                facing: Facing::East,
                triggered: false,
            },
            _ => BlockType::Solid,
        };
        vm.set_block(x, y, z, block);
    }
    vm
}

fn initialize(vm: &mut RedstoneVM, salt: u32) {
    for n in 0..vm.active.len() {
        let id = vm.active[n];
        vm.get_mut(id).timer = if (n as u32 + salt).is_multiple_of(7) {
            0
        } else {
            128 + (n as u32 + salt) as u8 % 128
        };
    }
}

fn assert_same(actual: &RedstoneVM, expected: &RedstoneVM) {
    assert_eq!(actual.tick, expected.tick);
    assert_eq!(actual.components, expected.components);
    assert_eq!(actual.movers, expected.movers);
    assert_eq!(actual.active, expected.active);
    assert_eq!(actual.min_timer(), expected.min_timer());
    for (a, b) in actual.layers.iter().zip(&expected.layers) {
        assert_eq!(
            a.as_ref().map(|cells| cells.len()),
            b.as_ref().map(|cells| cells.len())
        );
    }
    let mut a = Vec::new();
    let mut b = Vec::new();
    full_state(&mut a, actual);
    full_state(&mut b, expected);
    assert_eq!(a, b);
    for (&id, &other) in actual.active.iter().zip(&expected.active) {
        assert_eq!(actual.get(id).timer, expected.get(other).timer);
    }
}

#[test]
fn countdown_preserves_real_index_order_and_duplicate_visits() {
    let mut original = fixture(160);
    let dropper = original.idx(2, 0, 2);
    assert!(original.components.contains(&dropper) && original.movers.contains(&dropper));
    original.get_mut(dropper).timer = 200;
    original.count_down(32);
    assert_eq!(original.get(dropper).timer, 136);

    for count in [0, 1, 4, 17, 64, 160] {
        let mut actual = fixture(count);
        let mut expected = actual.clone();
        for salt in 0..128 {
            for k in [0, 1, 15, 32, 63, 256, 257] {
                // Refilling restores the prior valid timer range before each
                // independent countdown, even for cells in both indexes.
                initialize(&mut actual, salt);
                initialize(&mut expected, salt);
                actual.count_down(k);
                previous_count_down(&mut expected, k);
                assert_same(&actual, &expected);
            }
        }
    }
}

#[test]
fn countdown_preserves_lazy_layers_and_partial_mutations_on_underflow() {
    let mut actual = fixture(4);
    // Invalid/stale index into an unallocated but in-bounds layer: the former
    // accessor materialised an air layer even when its timer was already zero.
    let stale = actual.idx(1, 7, 1);
    actual.components.push(stale);
    let mut expected = actual.clone();
    actual.count_down(0);
    previous_count_down(&mut expected, 0);
    assert!(actual.layers[7].is_some());
    assert_same(&actual, &expected);

    // In Debug, a repeated dropper visit can underflow; the previous native
    // partial mutations and tick must match rather than silently deduplicating.
    let mut actual = fixture(4);
    let repeater = actual.idx(0, 0, 0);
    let hopper = actual.idx(1, 0, 1);
    let dropper = actual.idx(2, 0, 2);
    actual.get_mut(repeater).timer = 10;
    actual.get_mut(hopper).timer = 10;
    actual.get_mut(dropper).timer = 3;
    let mut expected = actual.clone();
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| actual.count_down(2)));
    let reference = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        previous_count_down(&mut expected, 2)
    }));
    assert_eq!(result.is_err(), reference.is_err());
    assert_eq!(result.is_err(), cfg!(debug_assertions));
    assert_same(&actual, &expected);
}

#[test]
fn actual_countdown_no_longer_allocates_a_detached_index_list() {
    const RUNS: usize = 4096;
    let mut actual = fixture(160);
    let mut old = actual.clone();
    let reference_count = measured(|| {
        for salt in 0..RUNS {
            initialize(&mut old, salt as u32);
            previous_count_down(black_box(&mut old), 1 + salt as u32 % 63);
        }
    });
    let count = measured(|| {
        for salt in 0..RUNS {
            initialize(&mut actual, salt as u32);
            black_box(&mut actual).count_down(1 + salt as u32 % 63);
        }
    });
    assert_same(&actual, &old);
    assert!(
        reference_count >= RUNS,
        "old allocator instrument: {reference_count}"
    );
    eprintln!(
        "{RUNS} real warmed grid countdowns: {reference_count} -> {count} allocations/reallocations"
    );
    assert_eq!(count, 0);
}
