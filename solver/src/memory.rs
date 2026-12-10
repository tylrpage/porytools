//! The memory a run holds, for the page's safety limits (`docs/solver.md`, "Running it"). On
//! WASM a run's memory is the module's linear memory, which only grows; natively there is no
//! limit and nothing is measured.
//!
//! Two guards keep a run that outgrows the browser from crashing its worker: the line rules
//! give up as Too big once the memory passes the limit they were given (`held`, checked at
//! each position), and an allocation that fails anyway is flagged (`ran_out`) before the WASM
//! stops, so the page can still answer Too big.

/// The bytes of memory held now: the WASM linear memory's size; none natively.
pub fn held() -> Option<u64> {
    #[cfg(target_arch = "wasm32")]
    {
        Some(core::arch::wasm32::memory_size(0) as u64 * 65_536)
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        None
    }
}

/// Whether an allocation has failed in this module (the WASM ran out of memory). Its run
/// stopped there; the worker that ran it is thrown away.
pub fn ran_out() -> bool {
    #[cfg(target_arch = "wasm32")]
    {
        wasm_alloc::FAILED.load(core::sync::atomic::Ordering::Relaxed)
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        false
    }
}

#[cfg(target_arch = "wasm32")]
mod wasm_alloc {
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::sync::atomic::{AtomicBool, Ordering};

    pub static FAILED: AtomicBool = AtomicBool::new(false);

    /// The system allocator, flagging a failed allocation.
    struct Flagging;

    fn flag(ptr: *mut u8) -> *mut u8 {
        if ptr.is_null() {
            FAILED.store(true, Ordering::Relaxed);
        }
        ptr
    }

    unsafe impl GlobalAlloc for Flagging {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            flag(unsafe { System.alloc(layout) })
        }
        unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
            flag(unsafe { System.alloc_zeroed(layout) })
        }
        unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
            unsafe { System.dealloc(ptr, layout) }
        }
        unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
            flag(unsafe { System.realloc(ptr, layout, new_size) })
        }
    }

    #[global_allocator]
    static FLAGGING: Flagging = Flagging;
}
