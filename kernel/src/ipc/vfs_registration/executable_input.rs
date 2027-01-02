//! Single-owner acquisition storage. Only the initialized prefix is readable.
use super::file::Error;
use crate::memory::{heap, pmm::PhysicalMemoryManager, vmm::VirtualMemoryManager};
use alloc::vec::Vec;
use core::sync::atomic::{AtomicBool, Ordering};
use x86_64::{
    structures::paging::{Page, PageTableFlags, PhysFrame, Size4KiB},
    VirtAddr,
};

const PAGE: usize = 4096;
const _: () = assert!(sunlight_ipc::vfs_rpc::file_transport::IO_BYTES == PAGE);
// Separate from BufferSlot so even dropping the acquisition before its result
// cannot allow another writer into a borrowed window.
static WINDOW_LIVE: AtomicBool = AtomicBool::new(false);

#[derive(Default)]
pub(crate) struct Input {
    small: Vec<u8>,
    window: Option<Window>,
}

struct Window {
    base: VirtAddr,
    hhdm: VirtAddr,
    size: usize,
    initialized: usize,
    zero: Option<PhysFrame>,
    frames: usize,
    tables: usize,
}

impl Window {
    fn page(&self, index: usize) -> Page<Size4KiB> {
        Page::from_start_address(self.base + (index * PAGE) as u64).unwrap()
    }

    fn append(&mut self, bytes: &[u8]) -> Result<(), Error> {
        let index = self.initialized / PAGE;
        let zero = super::zero_chunk(self.size, self.initialized, bytes)?;
        let mut pmm = crate::PMM.lock();
        // SAFETY: all roots share the kernel heap subtree. PMM serializes
        // changes, and only the window owner modifies these leaves.
        let mut vmm = unsafe { VirtualMemoryManager::init(self.hhdm) };
        let existing = self.zero.filter(|_| zero);
        let frame = if let Some(frame) = existing {
            frame
        } else {
            let addr = pmm.alloc_frame().ok_or(Error::Capacity)?;
            // SAFETY: exclusive new frame, not yet published. Initialize the
            // entire tail too, although the slice ends at the file length.
            unsafe {
                let ptr = (self.hhdm + addr.as_u64()).as_mut_ptr::<u8>();
                core::ptr::copy_nonoverlapping(bytes.as_ptr(), ptr, bytes.len());
                ptr.add(bytes.len()).write_bytes(0, PAGE - bytes.len());
            }
            PhysFrame::from_start_address(addr).unwrap()
        };
        let before = pmm.free_page_count();
        let flags = PageTableFlags::PRESENT | PageTableFlags::NO_EXECUTE;
        if vmm
            .map_page(self.page(index), frame, flags, &mut pmm)
            .is_err()
        {
            if existing.is_none() {
                pmm.free_frame(frame.start_address());
            }
            return Err(Error::Capacity);
        }
        self.tables += before - pmm.free_page_count();
        if existing.is_none() {
            self.frames += 1;
            if zero {
                self.zero = Some(frame);
            }
        }
        self.initialized += bytes.len();
        Ok(())
    }
}

impl Input {
    #[cfg(heap_attribution)]
    pub(crate) fn window_live() -> bool {
        WINDOW_LIVE.load(Ordering::Acquire)
    }

    pub(super) fn reserve(&mut self, size: usize) -> Result<(), Error> {
        if size <= 1024 * 1024 {
            return self
                .small
                .try_reserve_exact(size)
                .map_err(|_| Error::Capacity);
        }
        let hhdm = VirtAddr::new(crate::HHDM_REQ.response().ok_or(Error::Capacity)?.offset);
        // Reserve the region immediately beyond the full heap, including its
        // optional growth tail. Never cross into another PML4 slot.
        let heap = heap::heap_start();
        let base = heap
            .as_u64()
            .checked_add(heap::HEAP_SIZE as u64)
            .ok_or(Error::Capacity)?;
        let end = base.checked_add(size as u64).ok_or(Error::Capacity)?;
        if size > sunlight_ipc::vfs_rpc::file_transport::MAX_EXECUTABLE_BYTES
            || VirtAddr::new(end).p4_index() != heap.p4_index()
            || crate::PMM.lock().free_page_count() < 2 * size.div_ceil(PAGE) + 1024
        {
            return Err(Error::Capacity);
        }
        WINDOW_LIVE
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .map_err(|_| Error::Capacity)?;
        self.window = Some(Window {
            base: VirtAddr::new(base),
            hhdm,
            size,
            initialized: 0,
            zero: None,
            frames: 0,
            tables: 0,
        });
        Ok(())
    }

    pub(super) fn len(&self) -> usize {
        self.window
            .as_ref()
            .map_or(self.small.len(), |w| w.initialized)
    }

    pub(super) fn capacity(&self) -> usize {
        self.window
            .as_ref()
            .map_or(self.small.capacity(), |w| w.size.div_ceil(PAGE) * PAGE)
    }

    pub(super) fn append(&mut self, bytes: &[u8]) -> Result<(), Error> {
        if let Some(window) = &mut self.window {
            window.append(bytes)
        } else {
            self.small.extend_from_slice(bytes);
            Ok(())
        }
    }

    pub(crate) fn release(&mut self, pmm: &mut PhysicalMemoryManager) {
        if let Some(w) = self.window.take() {
            // SAFETY: same shared subtree as append. No slice can outlive
            // the exclusive borrow. Free the repeated zero frame only once.
            let mut vmm = unsafe { VirtualMemoryManager::init(w.hhdm) };
            let pages = w.initialized.div_ceil(PAGE);
            for i in 0..pages {
                let frame = vmm
                    .unmap_page(w.page(i), pmm)
                    .expect("missing executable page");
                if Some(frame) != w.zero {
                    pmm.free_frame(frame.start_address());
                }
            }
            if let Some(frame) = w.zero {
                pmm.free_frame(frame.start_address());
            }
            WINDOW_LIVE.store(false, Ordering::Release);
            crate::serial_println!(
                "[EXEC] released_pages={} free_pages={} window_pages={} new_tables={}",
                w.frames,
                pmm.free_page_count(),
                pages,
                w.tables
            );
        }
    }
}

impl core::ops::Deref for Input {
    type Target = [u8];
    fn deref(&self) -> &[u8] {
        match &self.window {
            Some(w) => {
                // Non-global supervisor leaves. Invalidate on the consuming
                // CPU before every borrow, including after parked migration.
                // CR3 switches flush non-global translations (no PCID).
                x86_64::instructions::tlb::flush_all();
                // SAFETY: a single virtual allocation with read-only pages.
                unsafe { core::slice::from_raw_parts(w.base.as_ptr(), w.initialized) }
            }
            None => &self.small,
        }
    }
}

impl Drop for Input {
    fn drop(&mut self) {
        if self.window.is_some() {
            self.release(&mut crate::PMM.lock());
        }
    }
}
