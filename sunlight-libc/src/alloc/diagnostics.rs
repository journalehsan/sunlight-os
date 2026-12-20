//! Fixed-size allocator observer, only linked in diagnostic builds.

use core::sync::atomic::{AtomicUsize, Ordering::Relaxed};

#[repr(C)]
struct Counters {
    peak_payload: AtomicUsize,
    peak_payload_operation: AtomicUsize,
    peak_occupied: AtomicUsize,
    peak_occupied_operation: AtomicUsize,
    largest_request: AtomicUsize,
    largest_request_operation: AtomicUsize,
    maps: AtomicUsize,
    failed_maps: AtomicUsize,
    first_map_cycles: AtomicUsize,
    later_map_cycles: AtomicUsize,
    max_later_map_cycles: AtomicUsize,
}

#[no_mangle]
#[used]
static SUNLIGHT_HEAP_DIAGNOSTICS: Counters = Counters {
    peak_payload: AtomicUsize::new(0),
    peak_payload_operation: AtomicUsize::new(0),
    peak_occupied: AtomicUsize::new(0),
    peak_occupied_operation: AtomicUsize::new(0),
    largest_request: AtomicUsize::new(0),
    largest_request_operation: AtomicUsize::new(0),
    maps: AtomicUsize::new(0),
    failed_maps: AtomicUsize::new(0),
    first_map_cycles: AtomicUsize::new(0),
    later_map_cycles: AtomicUsize::new(0),
    max_later_map_cycles: AtomicUsize::new(0),
};

static OPERATION: AtomicUsize = AtomicUsize::new(0);

/// Set the context for the next allocation in a single-threaded service.
pub fn set_operation(operation: usize) {
    OPERATION.store(operation, Relaxed);
}

fn record_peak(value: usize, peak: &AtomicUsize, operation: &AtomicUsize) {
    if value > peak.load(Relaxed) {
        peak.store(value, Relaxed);
        operation.store(OPERATION.load(Relaxed), Relaxed);
    }
}

pub(super) fn allocation(payload: usize, request: usize, occupied: usize) {
    let sample = &SUNLIGHT_HEAP_DIAGNOSTICS;
    record_peak(
        payload,
        &sample.peak_payload,
        &sample.peak_payload_operation,
    );
    record_peak(
        occupied,
        &sample.peak_occupied,
        &sample.peak_occupied_operation,
    );
    record_peak(
        request,
        &sample.largest_request,
        &sample.largest_request_operation,
    );
}

#[cfg(feature = "dynamic-heap")]
pub(super) fn cycles() -> usize {
    unsafe {
        core::arch::x86_64::_mm_lfence();
        core::arch::x86_64::_rdtsc() as usize
    }
}

#[cfg(feature = "dynamic-heap")]
pub(super) fn mapping(success: bool, elapsed: usize) {
    let sample = &SUNLIGHT_HEAP_DIAGNOSTICS;
    if !success {
        sample.failed_maps.fetch_add(1, Relaxed);
    } else if sample.maps.fetch_add(1, Relaxed) == 0 {
        sample.first_map_cycles.store(elapsed, Relaxed);
    } else {
        sample.later_map_cycles.fetch_add(elapsed, Relaxed);
        sample.max_later_map_cycles.fetch_max(elapsed, Relaxed);
    }
}
