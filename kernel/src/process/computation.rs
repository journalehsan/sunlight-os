//! Native, single-task computation profile. A measurement is never a service grant.
use super::Process;

pub(crate) enum Computation {
    #[cfg_attr(not(feature = "vfs_c2e_candidate"), allow(dead_code))]
    Initializing {
        slot: usize,
        started_ns: u64,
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
            Self::Managed { broker, .. } => match number {
                21 | 33 | 157 => true,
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
    let Some(Computation::Initializing { slot, started_ns }) = p.computation else {
        return u64::MAX;
    };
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
    if requested != slot as u64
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
