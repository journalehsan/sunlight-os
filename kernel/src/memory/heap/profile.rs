use super::{timestamp_cycles, ALLOCATOR};
use core::alloc::{GlobalAlloc, Layout};
use core::ptr::NonNull;
use spin::Mutex;

const LIVE_SAMPLES: usize = 16384;
const LATENCY_SAMPLES: usize = 2048;
const LATENCY_STRIDE: u64 = 16;

#[repr(C)]
struct Profile {
    allocs: u64,
    frees: u64,
    failures: u64,
    requested: u64,
    peak_requested: u64,
    peak_occupied: u64,
    peak_blocks: u64,
    largest_request: u64,
    largest_alignment: u64,
    live: [u32; LIVE_SAMPLES],
    alloc_cycles: [u64; LATENCY_SAMPLES],
    free_cycles: [u64; LATENCY_SAMPLES],
}

static HEAP_PROFILE: Mutex<Profile> = Mutex::new(Profile {
    allocs: 0,
    frees: 0,
    failures: 0,
    requested: 0,
    peak_requested: 0,
    peak_occupied: 0,
    peak_blocks: 0,
    largest_request: 0,
    largest_alignment: 0,
    live: [0; LIVE_SAMPLES],
    alloc_cycles: [0; LATENCY_SAMPLES],
    free_cycles: [0; LATENCY_SAMPLES],
});

impl Profile {
    fn note_live(&mut self, occupied: usize) {
        let index = (self.allocs + self.frees - 1) as usize % LIVE_SAMPLES;
        self.live[index] = occupied as u32;
    }
}

struct ProfiledAllocator;

#[global_allocator]
static PROFILED_ALLOCATOR: ProfiledAllocator = ProfiledAllocator;

unsafe impl GlobalAlloc for ProfiledAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let mut heap = ALLOCATOR.lock();
        let mut profile = HEAP_PROFILE.lock();
        let start = (profile.allocs % LATENCY_STRIDE == 0).then(timestamp_cycles);
        let result = heap.allocate_first_fit(layout);
        if let Ok(pointer) = result {
            if let Some(start) = start {
                let index = (profile.allocs / LATENCY_STRIDE) as usize % LATENCY_SAMPLES;
                profile.alloc_cycles[index] = timestamp_cycles().wrapping_sub(start);
            }
            profile.allocs += 1;
            profile.requested += layout.size() as u64;
            profile.peak_requested = profile.peak_requested.max(profile.requested);
            profile.peak_occupied = profile.peak_occupied.max(heap.used() as u64);
            profile.peak_blocks = profile.peak_blocks.max(profile.allocs - profile.frees);
            profile.largest_request = profile.largest_request.max(layout.size() as u64);
            profile.largest_alignment = profile.largest_alignment.max(layout.align() as u64);
            profile.note_live(heap.used());
            pointer.as_ptr()
        } else {
            profile.failures += 1;
            core::ptr::null_mut()
        }
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        let mut heap = ALLOCATOR.lock();
        let mut profile = HEAP_PROFILE.lock();
        let start = (profile.frees % LATENCY_STRIDE == 0).then(timestamp_cycles);
        unsafe { heap.deallocate(NonNull::new_unchecked(pointer), layout) };
        if let Some(start) = start {
            let index = (profile.frees / LATENCY_STRIDE) as usize % LATENCY_SAMPLES;
            profile.free_cycles[index] = timestamp_cycles().wrapping_sub(start);
        }
        profile.frees += 1;
        profile.requested -= layout.size() as u64;
        profile.note_live(heap.used());
    }
}

pub(crate) fn checkpoint(stage: &str) {
    let (backed, used, allocs, frees, peak, requested, biggest) = {
        let heap = ALLOCATOR.lock();
        let profile = HEAP_PROFILE.lock();
        (
            heap.size(),
            heap.used(),
            profile.allocs,
            profile.frees,
            profile.peak_occupied,
            profile.requested,
            profile.largest_request,
        )
    };
    crate::serial_println!(
        "[HEAP-04A] stage={} backed={} used={} allocs={} frees={} peak={} requested={} largest={}",
        stage,
        backed,
        used,
        allocs,
        frees,
        peak,
        requested,
        biggest
    );
}
