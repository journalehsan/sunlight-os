//! Native, single-task computation profile. A measurement is never a service grant.
use super::Process;

#[derive(Clone, Copy)]
pub(crate) enum Computation {
    #[cfg_attr(not(feature = "vfs_c2e_candidate"), allow(dead_code))]
    Initializing {
        slot: usize,
        started_ns: u64,
    },
    Handoff {
        slot: usize,
        started_ns: u64,
        package: [u64; 4],
        broker: u64,
        replaced: bool,
    },
    Managed {
        package: [u64; 4],
        broker: u64,
    },
    Sealed {
        package: [u64; 4],
    },
}

impl Computation {
    pub(crate) fn permits(
        &self,
        p: &Process,
        number: u64,
        arg: u64,
        token: u64,
        count: u64,
    ) -> bool {
        match self {
            Self::Initializing { .. } => true,
            Self::Handoff {
                replaced: false, ..
            } => matches!(number, 21 | 31 | 157),
            Self::Handoff { replaced: true, .. } => {
                matches!(number, 33 | 50 | 52 | 64 | 157)
                    || number == sunlight_ipc::SunlightSyscall::SealComputation as u64
            }
            Self::Managed { broker, .. } => match number {
                21 | 33 | 35 | 157 => true,
                // Only the copied VFS paths checked by authorize_path. No
                // inherited nonstandard slots, dup, IPC transfer or threads.
                40 => arg != 0 && token & 0x20000 != 0 && token & !0x202c3 == 0,
                60..=62 | 65 | 66 | 198 => true,
                41 | 153 => (3..256).contains(&arg),
                42 | 43 if (3..256).contains(&arg) && (1..=4096).contains(&count) => p
                    .fd_table
                    .get(arg as i32)
                    .is_some_and(|fd| fd.handle.is_service()),
                88 => arg == 1,
                1 => arg == sunlight_ipc::PRIVATE_OBJECT && token == *broker && count == 4,
                42 | 43 if (1..=4096).contains(&count) => {
                    let input = number == 42;
                    if !(input && arg == 0 || !input && matches!(arg, 1 | 2)) {
                        return false;
                    }
                    p.fd_table.get(arg as i32).is_some_and(|fd| {
                        let h = fd.handle;
                        h.is_service()
                            || (h.is_pipe() && h.pipe_is_write() != input)
                            || ((if input {
                                h.is_tty_stdin()
                            } else {
                                h.is_tty_stdout()
                            }) && p.tty_tab == Some(h.tty_tab()))
                    })
                }
                _ => false,
            },
            Self::Sealed { package } => *package != [0; 4] && matches!(number, 33 | 157),
        }
    }
}

const MANAGED: usize = 1 << 32;

// Qualification images opt in with a digest and ordered absolute runtime paths.
// Only the authenticated executable backing path can establish eligibility.
#[cfg(feature = "vfs_c2e_candidate")]
pub(crate) fn slot(path: &str) -> Option<usize> {
    option_env!("SUNLIGHT_COMPUTE_PATHS")
        .unwrap_or("")
        .split(':')
        .position(|item| item.starts_with('/') && item == path)
        .or_else(|| {
            option_env!("SUNLIGHT_MANAGED_PATHS")?
                .split(':')
                .position(|item| item.starts_with('/') && item == path)
                .map(|i| MANAGED + i)
        })
}

#[cfg(feature = "vfs_c2e_candidate")]
pub(crate) fn measure(path: &str, bytes: &[u8]) -> Result<Option<usize>, ()> {
    use sha2::{Digest, Sha256};
    let Some(slot) = slot(path) else {
        return Ok(None);
    };
    let expected = if slot >= MANAGED {
        option_env!("SUNLIGHT_MANAGED_SHA256")
    } else {
        option_env!("SUNLIGHT_COMPUTE_SHA256")
    }
    .ok_or(())?;
    if alloc::format!("{:x}", Sha256::digest(bytes)) != expected {
        return Err(());
    }
    Ok(Some(slot))
}

/// Caller holds the scheduler lock. Count resident user mappings only.
pub(crate) fn resident(p: &Process) -> Option<usize> {
    let hhdm = x86_64::VirtAddr::new(crate::HHDM_REQ.response()?.offset);
    let mut budget = 65536usize;
    // SAFETY: the owner is quiescent under SCHEDULER and uses the boot HHDM.
    unsafe {
        p.address_space
            .visit_user_frames_bounded(
                hhdm,
                |cost| {
                    if cost > budget {
                        return false;
                    }
                    budget -= cost;
                    true
                },
                |_, _| {},
            )
            .map(|pages| pages * 4096)
    }
}

pub(crate) fn seal(package: [u64; 4], requested: u64, broker: u64) -> u64 {
    let mut sched = crate::sched::SCHEDULER.lock();
    let Some(index) = sched.current_process_index() else {
        return u64::MAX;
    };
    let p: &Process = &sched.processes[index];
    let (slot, started_ns, worker) = match p.computation {
        Some(Computation::Initializing { slot, started_ns }) => (slot, started_ns, false),
        Some(Computation::Handoff {
            slot,
            started_ns,
            package: expected,
            broker: token,
            replaced: true,
        }) if package == expected && token == broker => (slot, started_ns, true),
        _ => return u64::MAX,
    };
    let original_slot = slot;
    let vm = p.address_space.identity();
    let managed = slot >= MANAGED;
    let slot = if managed { slot - MANAGED + 2 } else { slot };
    if managed {
        use crate::capability::{CapabilityRights, CapabilityToken, CAP_BROKER};
        let caps = CAP_BROKER.lock();
        if broker == crate::capability::SPAWN_TOKEN.0
            || !caps
                .token_owner(CapabilityToken(broker), CapabilityRights::SEND)
                .is_ok_and(|(_, pid)| {
                    sched
                        .process_index_by_pid(pid)
                        .is_some_and(|i| sched.processes[i].trusted_kv_service)
                })
            || !p.account_membership.is_some_and(|session| {
                caps.session_allocation_live(session, crate::timekeeping::global_ticks())
            })
        {
            return u64::MAX;
        }
    }
    if requested != (slot as u64 | ((worker as u64) << 63))
        || package == [0; 4]
        || !p.native_group_owner()
        || p.uid == 0
        || p.tty_generation == 0
        || !p.tty_tab.is_some_and(|tab| {
            crate::process::tty_io::winsize(tab as usize, p.tty_generation).is_some()
        })
        || sched
            .processes
            .iter()
            .any(|other| other.pid != p.pid && other.address_space.identity() == vm)
    {
        return u64::MAX;
    }
    if managed {
        // Only the three explicitly delegated streams may cross exec.
        if (0..256).any(|fd| p.fd_table.get(fd).is_some() != (fd < 3)) {
            return u64::MAX;
        }
        if !worker {
            let pid = p.pid;
            crate::serial_println!(
                "[COMPUTE-INIT] pid={} vm={} present={:?}",
                pid,
                vm.generation,
                resident(p)
            );
            sched.processes[index].computation = Some(Computation::Handoff {
                slot: original_slot,
                started_ns,
                package,
                broker,
                replaced: false,
            });
            return pid as u64;
        }
    }
    let stack = stack_present(p);
    crate::serial_println!(
        "[COMPUTE-STACK] pid={} reserved={} present={:?}",
        p.pid,
        super::layout::USER_STACK_SIZE,
        stack
    );
    let elapsed = crate::arch::x86_64::interrupts::now_ns().saturating_sub(started_ns);
    let pid = p.pid;
    crate::serial_println!(
        "[COMPUTE] pid={} vm={} uid={} tty={:?}/{} slot={} package={:x?} startup_ns={} resident={:?}",
        pid,
        vm.generation,
        p.uid,
        p.tty_tab,
        p.tty_generation,
        slot,
        package,
        elapsed,
        resident(p)
    );
    sched.processes[index].computation = Some(if managed {
        Computation::Managed { package, broker }
    } else {
        Computation::Sealed { package }
    });
    pid as u64
}

/// Re-authenticate the copied executable before committing the replacement.
/// No ordinary exec can manufacture or inherit a measured worker profile.
#[cfg(feature = "vfs_c2e_candidate")]
pub(crate) fn replacement(
    profile: Option<Computation>,
    path: &str,
    bytes: &[u8],
) -> Result<Option<Computation>, ()> {
    match profile {
        Some(Computation::Handoff {
            slot,
            started_ns,
            package,
            broker,
            replaced: false,
        }) if measure(path, bytes)? == Some(slot) => Ok(Some(Computation::Handoff {
            slot,
            started_ns,
            package,
            broker,
            replaced: true,
        })),
        Some(Computation::Handoff { .. }) => Err(()),
        _ => Ok(None),
    }
}

/// Match the exact bytes that will be submitted, including both rename
/// operands. Only the installed FAT State and volatile tmpfs are qualified.
pub(crate) fn authorize_path(bytes: &[u8]) -> bool {
    let scope = crate::sched::with_scheduler(|s| {
        let p = s.current_process();
        match p.computation {
            Some(Computation::Managed { package, .. }) => {
                Some(sunlight_ipc::application_files::Scope {
                    uid: p.uid,
                    package,
                    pid: p.pid as u64,
                })
            }
            _ => None,
        }
    });
    scope.is_none_or(|scope| core::str::from_utf8(bytes).is_ok_and(|path| scope.contains(path)))
}

/// Count present translations in the native main stack, excluding guards.
fn stack_present(p: &Process) -> Option<usize> {
    use super::layout::{USER_STACK_SIZE, USER_STACK_TOP};
    use x86_64::{structures::paging::Page, VirtAddr};
    let offset = VirtAddr::new(crate::HHDM_REQ.response()?.offset);
    let pages = (1..=USER_STACK_SIZE / 4096)
        .filter(|i| {
            let page = Page::containing_address(VirtAddr::new(USER_STACK_TOP - i * 4096));
            // SAFETY: seal holds the scheduler lock on the sole VM owner.
            unsafe { p.address_space.lookup_phys(page, offset).is_some() }
        })
        .count();
    Some(pages * 4096)
}
