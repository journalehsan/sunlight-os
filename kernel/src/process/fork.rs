use crate::memory::pmm::PhysicalMemoryManager;
use crate::sched::Scheduler;
use x86_64::VirtAddr;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ForkError {
    Unsupported,
}

/// Fork remains disabled until the child can receive independently owned page
/// tables and user frames. This function must fail before touching any state.
pub fn fork_current_process(
    _pmm: &mut PhysicalMemoryManager,
    _sched: &mut Scheduler,
    _hhdm_offset: VirtAddr,
) -> Result<usize, ForkError> {
    Err(ForkError::Unsupported)
}

// Linux fork requires a saved user context. Never enable the context-free
// native entry above. Only the VFS publication transaction can admit a child.
#[cfg(feature = "vfs_c2e_candidate")]
pub(crate) mod linux {
    use super::*;
    use crate::process::{
        address_space::AddressSpace,
        fd_table::FdTable,
        region::{MappingKind as K, RegionBacking as B, RegionPolicy},
        thread_admission as admission, Process, ThreadResources,
    };
    use alloc::boxed::Box;
    use x86_64::structures::paging::{Page, PhysFrame, Size4KiB};

    const UNSUPPORTED: u64 = 38;
    const NOMEM: u64 = 12;
    const AGAIN: u64 = 11;

    // SCHEDULER excludes VM mutations. Reject borrowers before reading any leaf.
    // Reservations are committed after each whole region. On failure reclaim
    // walks the private page tables, including leaves in the unfinished region.
    unsafe fn copy_vm(
        parent: &Process,
        pid: u32,
        pmm: &mut PhysicalMemoryManager,
        h: VirtAddr,
    ) -> Result<AddressSpace, u64> {
        let src = &parent.address_space;
        let mut dst = AddressSpace::try_new(pmm, h).map_err(|_| NOMEM)?;
        let result = (|| {
            let mut remaining = 4096u64;
            for i in 0..src.region_count() {
                let mut r = src.region_at(i).ok_or(UNSUPPORTED)?;
                remaining = remaining
                    .checked_sub((r.end - r.start) / 4096)
                    .ok_or(AGAIN)?;
                if r.policy.contains(RegionPolicy::SHARED) {
                    return Err(UNSUPPORTED);
                }
                let generation = dst.identity().generation;
                match (r.kind, r.backing) {
                    (K::ElfSegment, B::ElfImage(_)) => r.backing = B::ElfImage(generation),
                    (
                        K::UserStack,
                        B::MainStack {
                            owner,
                            generation: g,
                        },
                    ) if owner == parent.pid as u32 && g == src.identity().generation => {
                        r.backing = B::MainStack {
                            owner: pid,
                            generation,
                        };
                        dst.prepare_transaction_tables(
                            Page::containing_address(VirtAddr::new(r.start)),
                            pmm,
                            h,
                        )
                        .map_err(|_| NOMEM)?;
                    }
                    (K::UserStackGuard | K::UserStack | K::Brk | K::Anonymous, B::None) => {}
                    _ => return Err(UNSUPPORTED),
                }
                let reservation = dst.preflight_region(r).map_err(|_| NOMEM)?;
                let copied = (|| {
                    for addr in (r.start..r.end).step_by(4096) {
                        let page = Page::<Size4KiB>::containing_address(VirtAddr::new(addr));
                        let Some((phys, flags)) = src.lookup_entry(page, h) else {
                            if r.kind == K::UserStackGuard
                                || matches!(r.backing, B::MainStack { .. })
                                || (r.kind == K::Anonymous
                                    && r.policy.contains(RegionPolicy::DEMAND))
                            {
                                continue;
                            }
                            return Err(UNSUPPORTED);
                        };
                        if r.kind == K::UserStackGuard
                            || AddressSpace::protection_from_pte_flags(flags) != Ok(r.protection)
                        {
                            return Err(UNSUPPORTED);
                        }
                        let perms = AddressSpace::protection_to_pte_flags(r.protection)
                            .map_err(|_| UNSUPPORTED)?;
                        let frame = pmm.alloc_frame_owned(pid).ok_or(NOMEM)?;
                        core::ptr::copy_nonoverlapping(
                            (h + phys.as_u64()).as_ptr::<u8>(),
                            (h + frame.as_u64()).as_mut_ptr::<u8>(),
                            4096,
                        );
                        if dst
                            .map_page(
                                page,
                                PhysFrame::from_start_address_unchecked(frame),
                                perms,
                                pmm,
                                h,
                            )
                            .is_err()
                        {
                            pmm.free_frame(frame);
                            return Err(NOMEM);
                        }
                    }
                    Ok(())
                })();
                if let Err(e) = copied {
                    dst.cancel_region(reservation);
                    return Err(e);
                }
                dst.commit_region(reservation).map_err(|_| NOMEM)?;
            }
            Ok(())
        })();
        if let Err(e) = result {
            dst.reclaim_user_space(pmm, h, true);
            return Err(e);
        }
        Ok(dst)
    }

    #[inline(never)]
    pub(crate) fn prepare(
        sched: &mut Scheduler,
        pmm: &mut PhysicalMemoryManager,
        h: VirtAddr,
    ) -> Result<(Box<Process>, Box<FdTable>), u64> {
        sched.reserve_private_publication().map_err(|_| AGAIN)?;
        let pid = sched
            .next_process_pid()
            .filter(|&p| p <= 0xffffff)
            .ok_or(AGAIN)?;
        let p = sched.current_process();
        if !p.is_linux_compat()
            || !p.owns_address_space
            || p.is_exiting()
            || p.computation.is_some()
            || p.application_instance.is_some()
            || p.service_identity != 0
            || p.foreground.cancel != 0
            || p.foreground.forced_exit.is_some()
            || p.linux_signal.in_handler()
            || sched.processes.iter().any(|q| {
                q.pid != p.pid
                    && q.address_space.identity() == p.address_space.identity()
                    && q.state != crate::process::ProcessState::Reaped
            })
        {
            return Err(UNSUPPORTED);
        }
        for fd in 0..256 {
            if let Some(e) = p.fd_table.get(fd) {
                if e.handle.0 > 2 && !e.handle.is_pipe() && !(fd < 3 && e.handle.is_service()) {
                    return Err(UNSUPPORTED);
                }
            }
        }
        let snapshot = FdTable::try_thread_snapshot(Some(&p.fd_table)).map_err(|_| NOMEM)?;
        let mut slot = admission::try_box_uninit().map_err(|_| NOMEM)?;
        let executable = p
            .proc_executable
            .as_deref()
            .map(admission::try_string)
            .transpose()
            .map_err(|_| NOMEM)?;
        let args = admission::try_copy(&p.proc_args).map_err(|_| NOMEM)?;
        let resources = ThreadResources {
            env: crate::process::env::EnvMap::try_inherit(&p.env).map_err(|_| NOMEM)?,
            uid: p.uid,
            gid: p.gid,
            nice: p.nice,
            tty_tab: p.tty_tab,
            tty_generation: p.tty_generation,
            capabilities: admission::try_copy(&p.capabilities).map_err(|_| NOMEM)?,
            kernel_stack: crate::process::try_kernel_stack().map_err(|_| NOMEM)?,
            cwd: admission::try_string(&p.cwd).map_err(|_| NOMEM)?,
            fd_table: FdTable::try_init_boxed(
                admission::try_box_uninit().map_err(|_| NOMEM)?,
                || Ok(()),
            )
            .map_err(|_| NOMEM)?,
        };
        slot.write(Process::thread_with_resources(
            pid,
            p.pid,
            p.name_str(),
            p.address_space.shared_handle(),
            resources,
        ));
        let mut child = unsafe { slot.assume_init() };
        child.address_space = match unsafe { copy_vm(p, pid as u32, pmm, h) } {
            Ok(vm) => vm,
            Err(e) => {
                for fd in 0..3 {
                    let _ = child.fd_table.take(fd);
                }
                return Err(e);
            }
        };
        child.owns_address_space = true;
        child.linux_tgid = Some(pid);
        child.personality = p.personality;
        if let Some(state) = child.linux_state_mut() {
            state.tid_address = 0;
            state.robust_list_head = 0;
            state.robust_list_len = 0;
        }
        child.system_allocation = p.system_allocation;
        child.proc_executable = executable;
        child.proc_args = args;
        child.sunapp_key = p.sunapp_key;
        child.service_lookup_restrictions = p.service_lookup_restrictions;
        child.capability_mode = p.capability_mode;
        child.mmap_next = p.mmap_next;
        child.fs_base = p.fs_base;
        child.cpu_mask = p.cpu_mask;
        child.vfs_file_routed = p.vfs_file_routed;
        child.vfs_stat_routed = p.vfs_stat_routed;
        child.vfs_downloads_cwd = p.vfs_downloads_cwd;
        child.vfs_root_rebased = p.vfs_root_rebased;
        child
            .signal_state
            .set_blocked_mask(p.signal_state.get_blocked_mask());
        child.signal_state.linux_restorers = p.signal_state.linux_restorers;
        for signal in crate::arch::x86_64::linux_signal::CATCHABLE {
            let _ = child
                .signal_state
                .set_handler(signal, p.signal_state.get_handler(signal));
        }
        Ok((child, snapshot))
    }
}
