//! Single-owner acquisition storage. Only the initialized prefix is readable.
use super::file::Error;
use crate::memory::pmm::PhysicalMemoryManager;
use alloc::vec::Vec;
use x86_64::PhysAddr;

#[derive(Default)]
pub(crate) struct Input {
    small: Vec<u8>,
    run: Option<Run>,
}

struct Run {
    phys: PhysAddr,
    base: usize,
    pages: usize,
    initialized: usize,
}

impl Input {
    pub(super) fn reserve(&mut self, size: usize) -> Result<(), Error> {
        // Keep small inputs (including both pinned loaders) on the normal heap.
        if size <= 1024 * 1024 {
            return self
                .small
                .try_reserve_exact(size)
                .map_err(|_| Error::Capacity);
        }
        let offset = crate::HHDM_REQ.response().ok_or(Error::Capacity)?.offset;
        let pages = size.div_ceil(4096);
        let mut pmm = crate::PMM.lock();
        // Leave space for a same-sized private image and startup bookkeeping.
        if pmm.free_page_count() < 2 * pages + 1024 {
            return Err(Error::Capacity);
        }
        let phys = pmm.alloc_staging_frames(pages).ok_or(Error::Capacity)?;
        self.run = Some(Run {
            phys,
            base: (offset + phys.as_u64()) as usize,
            pages,
            initialized: 0,
        });
        Ok(())
    }

    pub(super) fn capacity(&self) -> usize {
        self.run
            .as_ref()
            .map_or(self.small.capacity(), |r| r.pages * 4096)
    }

    pub(super) fn extend_from_slice(&mut self, bytes: &[u8]) {
        if let Some(run) = &mut self.run {
            assert!(bytes.len() <= run.pages * 4096 - run.initialized);
            // SAFETY: this kernel-only run is exclusively owned until release.
            unsafe {
                core::ptr::copy_nonoverlapping(
                    bytes.as_ptr(),
                    (run.base + run.initialized) as *mut u8,
                    bytes.len(),
                );
            }
            run.initialized += bytes.len();
        } else {
            self.small.extend_from_slice(bytes);
        }
    }

    // Successful acquisition reaches image construction with PMM already held.
    pub(crate) fn release(&mut self, pmm: &mut PhysicalMemoryManager) {
        if let Some(run) = self.run.take() {
            for i in 0..run.pages {
                pmm.free_frame(run.phys + (i * 4096) as u64);
            }
            crate::serial_println!(
                "[EXEC] released_pages={} free_pages={}",
                run.pages,
                pmm.free_page_count()
            );
        }
    }
}

impl core::ops::Deref for Input {
    type Target = [u8];
    fn deref(&self) -> &[u8] {
        match &self.run {
            // SAFETY: append publishes only copied bytes. The borrow excludes release.
            Some(run) => unsafe {
                core::slice::from_raw_parts(run.base as *const u8, run.initialized)
            },
            None => &self.small,
        }
    }
}

impl Drop for Input {
    fn drop(&mut self) {
        if self.run.is_some() {
            self.release(&mut crate::PMM.lock());
        }
    }
}
