use super::{pmm::PhysicalMemoryManager, vmm::VirtualMemoryManager};
use linked_list_allocator::LockedHeap;
use x86_64::{
    structures::paging::{Page, PageSize, PageTableFlags, PhysFrame, Size4KiB},
    VirtAddr,
};

#[cfg(feature = "kernel_heap_profile")]
mod profile;
#[cfg(feature = "kernel_heap_profile")]
pub(crate) use profile::checkpoint;

const MIN_HEAP_START: u64 = 0xFFFF_FFFF_9000_0000;
const HEAP_ALIGNMENT: u64 = 2 * 1024 * 1024;
// Anonymous-page tracking and transactional mmap journals coexist with desktop
// service state. Native std's renderer and viewer each map a 128 MiB heap; leave
// room for candidate storage and creating workers under that load.
pub const HEAP_SIZE: usize = 16 * 1024 * 1024; // 16 MiB virtual capacity
pub const HEAP_PAGES: usize = HEAP_SIZE / Size4KiB::SIZE as usize;
#[cfg(feature = "incremental_kernel_heap")]
const INITIAL_PAGES: usize = HEAP_PAGES / 2;
#[cfg(not(feature = "incremental_kernel_heap"))]
const INITIAL_PAGES: usize = HEAP_PAGES;
#[cfg(feature = "incremental_kernel_heap")]
const GROWTH_PAGES: usize = 512;

extern "C" {
    static __kernel_end: u8;
}

pub fn heap_start() -> VirtAddr {
    let kernel_end = core::ptr::addr_of!(__kernel_end) as u64;
    let after_image = kernel_end
        .checked_add(HEAP_ALIGNMENT - 1)
        .expect("kernel image address overflow")
        & !(HEAP_ALIGNMENT - 1);
    let start = after_image.max(MIN_HEAP_START);
    start
        .checked_add(HEAP_SIZE as u64)
        .expect("kernel heap address overflow");
    VirtAddr::new(start)
}

#[cfg(vfs_teardown_denial)]
pub(crate) mod teardown_denial;

#[cfg(heap_attribution)]
mod balance;
#[cfg(heap_attribution)]
pub(crate) mod attribution;

#[cfg_attr(not(any(feature = "kernel_heap_profile", vfs_teardown_denial, heap_attribution)), global_allocator)]
static ALLOCATOR: LockedHeap = LockedHeap::empty();

pub fn init_heap(vmm: &mut VirtualMemoryManager, pmm: &mut PhysicalMemoryManager) {
    map_heap_pages(vmm, pmm, 0, INITIAL_PAGES);
    // SAFETY: the initial heap prefix is mapped exclusively to the allocator.
    unsafe {
        ALLOCATOR
            .lock()
            .init(heap_start().as_mut_ptr(), INITIAL_PAGES * 4096)
    };
}

fn map_heap_pages(
    vmm: &mut VirtualMemoryManager,
    pmm: &mut PhysicalMemoryManager,
    first: usize,
    end: usize,
) {
    use super::accounting::PhysicalMemoryClass;
    let start = heap_start();
    for i in first..end {
        let page = Page::from_start_address(start + i as u64 * Size4KiB::SIZE).unwrap();
        let frame = pmm
            .alloc_frame_class(PhysicalMemoryClass::KernelHeap)
            .expect("heap allocation failed");
        // SAFETY: frame address is valid and page-aligned; mapping new pages is safe.
        let phys = unsafe { PhysFrame::from_start_address_unchecked(frame) };
        vmm.map_page(
            page,
            phys,
            PageTableFlags::PRESENT | PageTableFlags::WRITABLE,
            pmm,
        )
        .expect("heap page map failed");
    }
}

#[cfg(any(feature = "kernel_heap_profile", feature = "incremental_kernel_heap"))]
fn timestamp_cycles() -> u64 {
    let low: u32;
    let high: u32;
    unsafe {
        core::arch::asm!("lfence", "rdtsc", "lfence", out("eax") low, out("edx") high,
            options(nostack, preserves_flags));
    }
    (u64::from(high) << 32) | u64::from(low)
}

/// Finish backing while the BSP owns the boot mapper and before any ordinary
/// allocation context can run. In particular, GlobalAlloc never enters PMM.
#[cfg(feature = "incremental_kernel_heap")]
pub(crate) fn finish_boot_backing(vmm: &mut VirtualMemoryManager, pmm: &mut PhysicalMemoryManager) {
    use super::accounting::{class_frame_count, PhysicalMemoryClass};
    let mut first = INITIAL_PAGES;
    assert_eq!(
        class_frame_count(PhysicalMemoryClass::KernelHeap),
        first as u64
    );
    #[cfg(feature = "incremental_kernel_heap_test")]
    test_boot_extent(vmm, first * 4096);
    while first < HEAP_PAGES {
        let end = (first + GROWTH_PAGES).min(HEAP_PAGES);
        let pages = end - first;
        let free_before = pmm.free_page_count();
        let start = timestamp_cycles();
        map_heap_pages(vmm, pmm, first, end);
        {
            let mut heap = ALLOCATOR.lock();
            assert_eq!(heap.size(), first * 4096);
            // SAFETY: the adjacent suffix was mapped above. No mappings are
            // replaced, and boot has not published any user roots or APs.
            unsafe { heap.extend(pages * 4096) };
        }
        let cycles = timestamp_cycles().wrapping_sub(start);
        let consumed = free_before - pmm.free_page_count();
        assert_eq!(
            class_frame_count(PhysicalMemoryClass::KernelHeap),
            end as u64
        );
        crate::serial_println!(
            "[HEAP-04A] grow before_pages={} after_pages={} table_pages={} cycles={}",
            first,
            end,
            consumed - pages,
            cycles
        );
        first = end;
        #[cfg(feature = "incremental_kernel_heap_test")]
        test_boot_extent(vmm, end * 4096);
    }
}

#[cfg(feature = "incremental_kernel_heap_test")]
pub(crate) fn test_boot_extent(vmm: &VirtualMemoryManager, bytes: usize) {
    use core::alloc::Layout;
    let mut heap = ALLOCATOR.lock();
    assert_eq!(heap.size(), bytes);
    assert_eq!(heap.used(), 0);
    let last = heap_start() + (bytes - 4096) as u64;
    assert!(vmm.translate(last).is_some());
    if bytes < HEAP_SIZE {
        assert!(vmm.translate(last + 4096u64).is_none());
    }
    let small = Layout::from_size_align(17, 4096).unwrap();
    for iteration in 0..64u8 {
        let ptr = heap.allocate_first_fit(small).unwrap();
        assert_eq!(ptr.as_ptr() as usize % small.align(), 0);
        unsafe {
            ptr.as_ptr().write_bytes(iteration, small.size());
            assert_eq!(ptr.as_ptr().add(16).read_volatile(), iteration);
            heap.deallocate(ptr, small);
        }
    }
    let too_large = Layout::from_size_align(bytes + 4096, 4096).unwrap();
    assert!(heap.allocate_first_fit(too_large).is_err());
    let entire = Layout::from_size_align(bytes, 4096).unwrap();
    let ptr = heap.allocate_first_fit(entire).unwrap();
    assert!(heap.allocate_first_fit(small).is_err());
    for offset in (0..bytes).step_by(4096) {
        let value = (offset / 4096) as u8;
        unsafe { ptr.as_ptr().add(offset).write_volatile(value) };
    }
    for offset in (0..bytes).step_by(4096) {
        assert_eq!(
            unsafe { ptr.as_ptr().add(offset).read_volatile() },
            (offset / 4096) as u8
        );
    }
    unsafe { heap.deallocate(ptr, entire) };
    assert_eq!(heap.used(), 0);
    drop(heap);
    crate::serial_println!("[HEAP-04A] extent passed bytes={}", bytes);
}

pub fn heap_diagnostic() {
    let heap = ALLOCATOR.lock();
    crate::serial_println!(
        "[HEAP-DIAG] total={} used={} free={}",
        heap.size(),
        heap.used(),
        heap.free(),
    );
}

/// Lightweight heap accounting snapshot for telemetry.
#[derive(Clone, Copy, Default)]
pub struct HeapStats {
    pub allocated: usize,
    pub free: usize,
    pub reusable: usize,
}

pub fn heap_stats() -> HeapStats {
    let heap = ALLOCATOR.lock();
    let used = heap.used();
    let free = heap.free();
    // "reusable" is the free pool; treat used as allocated.
    HeapStats {
        allocated: used,
        free,
        reusable: free,
    }
}

#[cfg(feature = "zram_pressure_test")]
pub(crate) fn try_heap_usage() -> Option<(usize, usize)> {
    ALLOCATOR.try_lock().map(|heap| (heap.used(), heap.free()))
}
