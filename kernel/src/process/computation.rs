//! Native, single-task computation profile. A measurement is never a service grant.
use super::Process;

pub(crate) enum Computation {
    #[cfg_attr(not(feature = "vfs_c2e_candidate"), allow(dead_code))]
    Initializing { slot: usize, started_ns: u64 },
    Sealed { package: [u64; 4] },
}

impl Computation {
    pub(crate) fn permits(&self, number: u64) -> bool {
        match self {
            Self::Initializing { .. } => true,
            Self::Sealed { package } => *package != [0; 4] && matches!(number, 33 | 157),
        }
    }
}

// Qualification images opt in with a digest and ordered absolute runtime paths.
// Only the authenticated executable backing path can establish eligibility.
#[cfg(feature = "vfs_c2e_candidate")]
pub(crate) fn measure(path: &str, bytes: &[u8]) -> Option<usize> {
    use sha2::{Digest, Sha256};
    let expected = option_env!("SUNLIGHT_COMPUTE_SHA256")?;
    let slot = option_env!("SUNLIGHT_COMPUTE_PATHS")?
        .split(':')
        .position(|item| item.starts_with('/') && item == path)?;
    (alloc::format!("{:x}", Sha256::digest(bytes)) == expected).then_some(slot)
}

pub(crate) fn seal(package: [u64; 4], requested: u64) -> u64 {
    let mut sched = crate::sched::SCHEDULER.lock();
    let Some(index) = sched.current_process_index() else {
        return u64::MAX;
    };
    let p: &Process = &sched.processes[index];
    let Some(Computation::Initializing { slot, started_ns }) = p.computation else {
        return u64::MAX;
    };
    let vm = p.address_space.identity();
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
        "[COMPUTE] pid={} vm={} uid={} tty={:?}/{} slot={} package={:x?} startup_ns={}",
        pid,
        vm.generation,
        p.uid,
        p.tty_tab,
        p.tty_generation,
        slot,
        package,
        elapsed
    );
    sched.processes[index].computation = Some(Computation::Sealed { package });
    pid as u64
}
