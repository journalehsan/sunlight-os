//! One logical arena at the original native mmap address. The initial eager
//! mapping advances the native VM cursor by the full span; automatic native
//! mappings never recycle its released suffix. Growth maps exactly that
//! suffix without replacing any existing mapping.

use super::{align_up, cmp, ptr, Heap, FREE_BLOCK_SIZE, HEAP_SIZE};
use crate::mman;

const PAGE: usize = 4096;
const QUANTUM: usize = 256 * 1024;

#[repr(C)]
pub(super) struct ProcessHeap {
    arena: Heap,
    committed: usize,
}

impl ProcessHeap {
    pub(super) const fn new() -> Self {
        Self {
            arena: Heap::new(),
            committed: 0,
        }
    }

    pub(super) fn capacity(&self) -> usize {
        self.committed
    }

    pub(super) fn region_for(&mut self, address: usize) -> Option<&mut Heap> {
        (self.arena.start <= address && address < self.arena.start + self.committed)
            .then_some(&mut self.arena)
    }

    pub(super) unsafe fn allocate(&mut self, size: usize, align: usize) -> (*mut u8, usize) {
        let first = !self.arena.initialized;
        if first {
            let Some(base) = map(ptr::null_mut(), HEAP_SIZE) else {
                return (ptr::null_mut(), 0);
            };
            if !self.arena.initialize_region(base, HEAP_SIZE) {
                return (ptr::null_mut(), 0);
            }
            self.committed = HEAP_SIZE;
        }

        let base = self.arena.start;
        let committed = &mut self.committed;
        let mut first_needed = FREE_BLOCK_SIZE;
        let result = self.arena.allocate_backing_with(size, align, |end| {
            let needed = end - base;
            first_needed = needed;
            if needed <= *committed {
                return true;
            }
            let preferred = align_up(needed, QUANTUM).unwrap();
            let minimum = align_up(needed, PAGE).unwrap();
            let start = (base + *committed) as *mut u8;
            for target in [preferred, minimum] {
                if map(start, target - *committed).is_some() {
                    *committed = target;
                    return true;
                }
                if preferred == minimum {
                    break;
                }
            }
            false
        });
        if first {
            trim(base, first_needed, committed);
        }
        result
    }

    pub(super) unsafe fn release(&mut self, address: usize, size: usize, align: usize) -> bool {
        let base = self.arena.start;
        let committed = &mut self.committed;
        self.arena
            .release_backing_with(address, size, align, |end| {
                trim(base, end - base, committed);
            })
    }

    pub(super) unsafe fn free_list_summary(&self) -> (usize, usize, usize) {
        self.arena.free_list_summary()
    }

    #[cfg(test)]
    pub(super) unsafe fn invariants_hold(&self) -> bool {
        if !self.arena.invariants_hold() || self.committed > HEAP_SIZE {
            return false;
        }
        let mut node = self.arena.head;
        while !node.is_null() {
            if node as usize + FREE_BLOCK_SIZE > self.arena.start + self.committed {
                return false;
            }
            node = (*node).next;
        }
        true
    }
}

fn trim(base: usize, needed: usize, committed: &mut usize) {
    let retained = cmp::max(QUANTUM, align_up(needed, QUANTUM).unwrap());
    if retained < *committed && unmap((base + retained) as *mut u8, *committed - retained) {
        *committed = retained;
    }
}

fn map(address: *mut u8, length: usize) -> Option<*mut u8> {
    let flags = mman::MAP_PRIVATE
        | mman::MAP_ANONYMOUS
        | if address.is_null() {
            0
        } else {
            mman::MAP_FIXED_NOREPLACE
        };
    let protection = mman::PROT_READ | mman::PROT_WRITE;
    #[cfg(not(all(test, target_os = "linux")))]
    {
        super::map_heap(address, length, protection, flags, -1, 0).ok()
    }
    #[cfg(all(test, target_os = "linux"))]
    {
        if !address.is_null() {
            return (unsafe { host::mprotect(address.cast(), length, protection as i32) } == 0)
                .then_some(address);
        }
        let mapped = unsafe {
            host::mmap(
                address.cast(),
                length,
                protection as i32,
                flags as i32,
                -1,
                0,
            )
        }
        .cast::<u8>();
        (mapped != mman::MAP_FAILED).then_some(mapped)
    }
}

fn unmap(address: *mut u8, length: usize) -> bool {
    #[cfg(not(all(test, target_os = "linux")))]
    {
        mman::munmap(address, length).is_ok()
    }
    #[cfg(all(test, target_os = "linux"))]
    {
        unsafe { host::mprotect(address.cast(), length, mman::PROT_NONE as i32) == 0 }
    }
}

#[cfg(all(test, target_os = "linux"))]
mod host {
    use core::ffi::c_void;
    extern "C" {
        pub(super) fn mmap(
            address: *mut c_void,
            length: usize,
            protection: i32,
            flags: i32,
            fd: i32,
            offset: isize,
        ) -> *mut c_void;
        pub(super) fn mprotect(address: *mut c_void, length: usize, protection: i32) -> i32;
        pub(super) fn munmap(address: *mut c_void, length: usize) -> i32;
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;
    use crate::alloc::allocation_layout;

    #[test]
    fn matches_original_first_fit_across_backing_boundaries() {
        unsafe {
            let mut display = ProcessHeap::new();
            let (warm, occupied) = display.allocate(72, 16);
            assert!(!warm.is_null());
            assert!(display.release(warm as usize, occupied, 16));
            assert_eq!(display.capacity(), QUANTUM);

            let reference_mapping = map(ptr::null_mut(), 2 * HEAP_SIZE).unwrap();
            let offset =
                display.arena.start.wrapping_sub(reference_mapping as usize) & (HEAP_SIZE - 1);
            let mut reference = Heap::new();
            assert!(reference.initialize_region(reference_mapping.add(offset), HEAP_SIZE));

            let mut live = [(0, 0, 0, 0); 48];
            let mut random = 0x3786e6d1u32;
            let mut growths = 0;
            for step in 0..4096 {
                random = random.wrapping_mul(1664525).wrapping_add(1013904223);
                let slot = &mut live[((random >> 16) as usize) % 48];
                let (candidate, original, occupied, align) = *slot;
                if occupied != 0 {
                    assert!(display.release(candidate, occupied, align));
                    assert!(reference.release_backing(original, occupied, align));
                    *slot = (0, 0, 0, 0);
                } else {
                    let size = match step % 13 {
                        0 => HEAP_SIZE - 64,
                        1..=3 => (random as usize & 0xfffff) + 1,
                        _ => (random as usize & 0x3fff) + 1,
                    };
                    let (size, align, _) =
                        allocation_layout(size, 1 << ((random >> 24) % 17)).unwrap();
                    let prior = display.capacity();
                    let (candidate, actual) = display.allocate(size, align);
                    let (original, expected) = reference.allocate_backing(size, align);
                    assert_eq!(candidate.is_null(), original.is_null(), "step {step}");
                    assert_eq!(actual, expected, "step {step}");
                    if !candidate.is_null() {
                        assert_eq!(
                            candidate as usize - display.arena.start,
                            original as usize - reference.start,
                            "step {step}"
                        );
                        candidate.write_volatile(0x51);
                        candidate.add(actual - 1).write_volatile(0x9e);
                        *slot = (candidate as usize, original as usize, actual, align);
                    }
                    growths += usize::from(display.capacity() > prior);
                }
                assert_eq!(display.free_list_summary(), reference.free_list_summary());
                assert!(display.invariants_hold());
            }
            for (candidate, original, occupied, align) in live {
                if occupied != 0 {
                    assert_eq!((candidate as *const u8).read_volatile(), 0x51);
                    assert_eq!(
                        ((candidate + occupied - 1) as *const u8).read_volatile(),
                        0x9e
                    );
                    assert!(display.release(candidate, occupied, align));
                    assert!(reference.release_backing(original, occupied, align));
                }
            }
            assert!(growths > 1);
            assert_eq!(display.capacity(), QUANTUM);
            assert_eq!(display.free_list_summary(), (HEAP_SIZE, HEAP_SIZE, 1));
            let (near, occupied) = display.allocate(HEAP_SIZE, 16);
            assert_eq!(near as usize, display.arena.start);
            assert_eq!(occupied, HEAP_SIZE);
            assert!(display.release(near as usize, occupied, 16));
            assert_eq!(display.capacity(), QUANTUM);
            assert_eq!(host::munmap(display.arena.start as *mut _, HEAP_SIZE), 0);
            assert_eq!(host::munmap(reference_mapping.cast(), 2 * HEAP_SIZE), 0);
        }
    }
}
