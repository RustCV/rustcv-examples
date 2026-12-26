//! Thread-local scoped heap allocation tracker for verifying RustCV's zero-allocation
//! `*_into` operator contract live inside a GUI application.
//!
//! Because `egui` performs routine heap allocations while laying out and painting widgets,
//! an unscoped global counter would conflate GUI overhead with `rustcv` operator behavior.
//! [`ScopedCountingAlloc`] wraps [`std::alloc::System`] and counts allocations *only* on
//! the current thread while inside [`measure_allocations`].

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

/// Heap allocation statistics captured during a [`measure_allocations`] scope.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct AllocStats {
    /// Total number of `alloc`, `alloc_zeroed`, and `realloc` calls observed.
    pub count: usize,
    /// Total number of bytes requested across all counted allocations.
    pub bytes: usize,
}

thread_local! {
    /// Whether allocation tracking is currently active on this thread.
    static TRACKING_ACTIVE: Cell<bool> = const { Cell::new(false) };
    /// Number of allocations counted during the current measurement scope.
    static ALLOC_COUNT: Cell<usize> = const { Cell::new(0) };
    /// Total bytes requested during the current measurement scope.
    static ALLOC_BYTES: Cell<usize> = const { Cell::new(0) };
}

/// Global allocator wrapper that delegates every allocation to [`System`] while recording
/// per-thread allocation counts inside [`measure_allocations`] scopes.
pub struct ScopedCountingAlloc;

impl ScopedCountingAlloc {
    /// Record an allocation event if tracking is enabled on the calling thread.
    #[inline]
    fn record(size: usize) {
        let _ = TRACKING_ACTIVE.try_with(|active| {
            if active.get() {
                let _ = ALLOC_COUNT.try_with(|c| c.set(c.get().saturating_add(1)));
                let _ = ALLOC_BYTES.try_with(|b| b.set(b.get().saturating_add(size)));
            }
        });
    }
}

// SAFETY: Every method delegates directly to `std::alloc::System` with identical layout and
// pointer arguments, adding only lock-free thread-local integer increments.
unsafe impl GlobalAlloc for ScopedCountingAlloc {
    #[inline]
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        Self::record(layout.size());
        unsafe { System.alloc(layout) }
    }

    #[inline]
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }

    #[inline]
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        Self::record(layout.size());
        unsafe { System.alloc_zeroed(layout) }
    }

    #[inline]
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        Self::record(new_size);
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

/// RAII guard ensuring `TRACKING_ACTIVE` is restored even if the measured closure unwinds.
struct ScopeGuard {
    prev_active: bool,
    prev_count: usize,
    prev_bytes: usize,
}

impl Drop for ScopeGuard {
    fn drop(&mut self) {
        let _ = TRACKING_ACTIVE.try_with(|a| a.set(self.prev_active));
        let _ = ALLOC_COUNT.try_with(|c| c.set(self.prev_count));
        let _ = ALLOC_BYTES.try_with(|b| b.set(self.prev_bytes));
    }
}

/// Execute `f` while counting heap allocations made on the current thread.
///
/// Supports nesting safely by restoring any outer measurement state on drop.
pub fn measure_allocations<F, R>(f: F) -> (R, AllocStats)
where
    F: FnOnce() -> R,
{
    let prev_active = TRACKING_ACTIVE.with(Cell::get);
    let prev_count = ALLOC_COUNT.with(Cell::get);
    let prev_bytes = ALLOC_BYTES.with(Cell::get);

    TRACKING_ACTIVE.with(|a| a.set(true));
    ALLOC_COUNT.with(|c| c.set(0));
    ALLOC_BYTES.with(|b| b.set(0));

    let _guard = ScopeGuard {
        prev_active,
        prev_count,
        prev_bytes,
    };

    let result = f();
    let stats = AllocStats {
        count: ALLOC_COUNT.with(Cell::get),
        bytes: ALLOC_BYTES.with(Cell::get),
    };
    (result, stats)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zero_alloc_scope_reports_zero() {
        let mut buf = vec![0u8; 256];
        let (sum, stats) = measure_allocations(|| {
            buf.fill(42);
            buf.iter().map(|&b| usize::from(b)).sum::<usize>()
        });
        assert_eq!(sum, 256 * 42);
        assert_eq!(stats.count, 0);
        assert_eq!(stats.bytes, 0);
    }

    #[test]
    fn allocating_scope_reports_nonzero() {
        let (len, stats) = measure_allocations(|| {
            let v: Vec<u8> = vec![1; 1024];
            v.len()
        });
        assert_eq!(len, 1024);
        assert!(stats.count >= 1);
        assert!(stats.bytes >= 1024);
    }
}
