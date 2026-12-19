use super::{PhysicalMemoryManager, Scheduler};
use crate::process::{layout::*, region::MappingKind, ProcessState};
use core::sync::atomic::{AtomicU64, Ordering};
use x86_64::{
    structures::paging::{Page, PageTableFlags as Flags},
    VirtAddr,
};

pub(super) fn capture(sched: &Scheduler, pmm: &PhysicalMemoryManager, seconds: u64) {
    static NEXT: AtomicU64 = AtomicU64::new(10);
    let next = NEXT.load(Ordering::Relaxed);
    if seconds < next || next > 190 {
        return;
    }
    NEXT.store(next + 30, Ordering::Relaxed);
    let hhdm = VirtAddr::new(crate::HHDM_REQ.response().unwrap().offset);
    for proc in &sched.processes {
        let space = &proc.address_space;
        if !proc.owns_address_space
            || proc.is_linux_compat()
            || matches!(proc.state, ProcessState::Finished | ProcessState::Reaped)
            || !space
                .lookup_region(USER_STACK_TOP - 4096)
                .is_some_and(|region| region.kind == MappingKind::UserStack)
        {
            continue;
        }
        let mut counts = [0usize; 5];
        let mut depth = 0;
        let mut budget = 16384;
        for index in 0..space.region_count() {
            let Some(region) = space.region_at(index) else {
                continue;
            };
            let bucket = match region.kind {
                MappingKind::UserStack if region.end == USER_STACK_TOP => 0,
                MappingKind::ElfSegment => 1,
                MappingKind::Brk => 2,
                MappingKind::Anonymous => 3,
                MappingKind::SharedMemory => 4,
                _ => continue,
            };
            for address in (region.start..region.end).step_by(4096) {
                if bucket != 0 {
                    if budget == 0 {
                        break;
                    }
                    budget -= 1;
                }
                let page = Page::containing_address(VirtAddr::new(address));
                let Some((frame, flags)) = (unsafe { space.lookup_entry(page, hhdm) }) else {
                    continue;
                };
                if flags.contains(Flags::PRESENT)
                    && (bucket == 4 || pmm.owner_of(frame) == Some(proc.pid as u32))
                {
                    counts[bucket] += 1;
                    if bucket == 0 && flags.contains(Flags::ACCESSED) {
                        depth = depth.max((USER_STACK_TOP - address) / 4096);
                    }
                }
            }
        }
        crate::serial_println!("[M02] t={} pid={} vm={} stack={} depth={} elf={} brk={} anon={} shm={} capped={} name={}",
            seconds, proc.pid, space.identity().generation, counts[0], depth, counts[1], counts[2], counts[3], counts[4], budget == 0, proc.name_str());
    }
}
