//! Shared thread-local allocation accounting for native host regressions.
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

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

pub(crate) fn measured(run: impl FnOnce()) -> usize {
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
