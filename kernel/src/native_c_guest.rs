//! Boot and resource accounting for the opt-in Ring 3 Native C runner.
use crate::memory::accounting::{class_frame_count, PhysicalMemoryClass as Class};
use crate::process::address_space::ReclaimStats;
use crate::process::fd_table::{CapRights, FdTable, FileHandle};
use crate::process::Process;
use crate::sched::Scheduler;
use core::sync::atomic::{AtomicI64, AtomicUsize, Ordering};
use x86_64::VirtAddr;

// The generated case manifest is consumed by the Ring 3 runner. The kernel
// only needs the support images and the network setup decision.
include!(env!("SUNLIGHT_NATIVE_C_MANIFEST"));

const RUNNER: usize = 5;
pub const IDENTITY_TEST: bool = option_env!("SUNLIGHT_IDENTITY_TEST").is_some();
pub const SSH_AUTH_TEST: bool = option_env!("SUNLIGHT_SSH_AUTH_TEST").is_some();

pub fn identity_owner() -> bool {
    IDENTITY_TEST && crate::sched::with_scheduler(|sched| is_case(sched.current_process()))
}
const NET: usize = 6;
const SUPPORT: usize = 7;
const BROKER: usize = 8;
const SESSIOND: usize = 9;
pub const SSH_SHELL_TEST: bool = SSH_AUTH_TEST && !REMOTE_SESSIOND.is_empty();
pub const REMOTE_TEST: bool = SSH_AUTH_TEST && !REMOTE_BROKER.is_empty() && !SSH_SHELL_TEST;

pub fn ssh_sessiond(process: &Process) -> bool {
    SSH_SHELL_TEST && process.pid == SESSIOND && process.trusted_session_service
}

pub fn ssh_shell_client(process: &Process) -> bool {
    SSH_SHELL_TEST && ssh_auth_client(process)
}

pub fn ssh_shell_client_call(receiver: &Process, label: u64) -> bool {
    use sunlight_ipc::{accounts::*, PtyMsg};
    match receiver.pid {
        SUPPORT => label == SSH_KEY_CHECK,
        SESSIOND => (SSH_SHELL_OPEN..=SSH_SHELL_CLOSE).contains(&label),
        BROKER => matches!(label, PtyMsg::READ_MASTER | PtyMsg::WRITE_MASTER),
        _ => true,
    }
}

pub fn shell_admitted(sender: &Process, receiver: &Process, label: u64) -> bool {
    use sunlight_ipc::accounts::*;
    match label {
        SSH_SHELL_OPEN..=SSH_SHELL_CLOSE => ssh_auth_client(sender) && ssh_sessiond(receiver),
        SSH_PTY_CREATE => ssh_sessiond(sender) && receiver.pid == BROKER && receiver.trusted_pty_service,
        _ => false,
    }
}

pub fn remote_admitted(sender: &Process, receiver: &Process, label: u64) -> bool {
    SSH_AUTH_TEST && !REMOTE_BROKER.is_empty() && receiver.pid == BROKER
        && receiver.trusted_pty_service && if label == sunlight_ipc::accounts::SSH_ARM {
            ssh_auth_account(sender)
        } else {
            ssh_auth_client(sender)
        }
}

pub fn ssh_auth_client(process: &Process) -> bool {
    use crate::ipc::ServiceCapability;
    SSH_AUTH_TEST && is_case(process)
        && process.service_lookup_restrictions.is_some_and(|mask|
            mask & ServiceCapability::Authentication.bit() != 0)
}

pub fn ssh_auth_account(process: &Process) -> bool {
    SSH_AUTH_TEST && process.pid == SUPPORT && process.trusted_auth_broker
}
const RUNNER_ELF: &[u8] = include_bytes!(env!("SUNLIGHT_NATIVE_C_RUNNER"));
static CASE: AtomicUsize = AtomicUsize::new(0);
static SERVICE_EXIT: AtomicI64 = AtomicI64::new(i64::MIN);

fn support(sched: &mut Scheduler, hhdm: VirtAddr, pid: usize, name: &str, bytes: &[u8]) {
    let mut pmm = crate::PMM.lock();
    let mut process = unsafe { Process::new(pid, 0, name, &mut pmm, hhdm) };
    process.system_allocation = true;
    if pid == RUNNER {
        process.uid = if PROTECTED_STAGING || IDENTITY_TEST { 0 } else { 1000 };
        process.gid = process.uid;
        process.vfs_root_metadata = true;
        process.vfs_boot_root = true;
        process.vfs_stat_routed = true;
        process.vfs_file_routed = true;
    }
    if SSH_AUTH_TEST && pid == SUPPORT {
        process.trusted_auth_broker = true;
        process.vfs_root_metadata = true;
        process.vfs_boot_root = true;
        process.vfs_file_routed = true;
        process.vfs_stat_routed = true;
        use crate::ipc::ServiceCapability;
        process.service_lookup_restrictions = Some(ServiceCapability::HostKeyAdmin.bit()
            | if REMOTE_TEST { ServiceCapability::Pty.bit() } else { 0 });
    }
    crate::process::spawn::exec_into_process(
        bytes, &mut process, &mut pmm, hhdm, &[name.as_bytes()], &[], false,
    ).unwrap_or_else(|error| panic!("native C support ELF {}: {:?}", name, error));
    if pid == BROKER && (REMOTE_TEST || SSH_SHELL_TEST) {
        process.trusted_pty_service = true;
    }
    if pid == SESSIOND && SSH_SHELL_TEST {
        process.set_initial_args(crate::capability::SPAWN_TOKEN.0, 0, 0, 0);
        process.trusted_session_service = true;
        process.vfs_root_metadata = true;
        process.vfs_boot_root = true;
        process.vfs_file_routed = true;
        process.vfs_stat_routed = true;
    }
    if pid == 1 && SSH_SHELL_TEST {
        process.set_initial_args(0, 0, 0, 0);
    }
    drop(pmm);
    if pid == RUNNER && IDENTITY_TEST {
        assert!(sched.supervision.install_bootstrap(Scheduler::supervision_identity(&process)));
    }
    let slot = sched.add_process(process);
    sched.enqueue_ready(slot);
}

pub fn boot(hhdm: VirtAddr) -> ! {
    crate::serial_println!(
        "[NATIVE-C-RUNNER] cpus={} entropy={}",
        crate::sched::ONLINE_CORES.load(Ordering::Acquire),
        crate::entropy::is_ready()
    );
    crate::sched::with_scheduler(|sched| {
        // Init with zero spawn token runs the production registry only.
        support(sched, hhdm, 1, "init", INIT_ELF);
        if !RAND_ELF.is_empty() {
            support(sched, hhdm, 2, "rand_service", RAND_ELF);
        }
        let mut pmm = crate::PMM.lock();
        let mut vfs = unsafe { Process::new(3, 0, "vfs_server", &mut pmm, hhdm) };
        vfs.system_allocation = true;
        vfs.trusted_vfs_service = true;
        let entry = crate::process::elf_loader::load_elf(
            crate::VFS_SERVER_ELF_BYTES, &mut vfs, &mut pmm, hhdm,
        ).expect("Native C VFS ELF");
        crate::process::spawn::map_boot_user_stack(&mut vfs, &mut pmm, hhdm)
            .expect("Native C VFS stack");
        vfs.init_context(entry, crate::layout::USER_STACK_TOP);
        drop(pmm);
        let slot = sched.add_process(vfs);
        sched.enqueue_ready(slot);
        support(sched, hhdm, RUNNER, "native-c-runner", RUNNER_ELF);
        if !NET_ELF.is_empty() {
            support(sched, hhdm, NET, "net_server", NET_ELF);
        }
        if !SERVICE_ELF.is_empty() {
            let name = if SSH_AUTH_TEST { "uac_service" } else { "tcp-echo-service" };
            support(sched, hhdm, SUPPORT, name, SERVICE_ELF);
        }
        if SSH_AUTH_TEST && !REMOTE_BROKER.is_empty() {
            support(sched, hhdm, BROKER, "pty_server", REMOTE_BROKER);
        }
        if SSH_SHELL_TEST {
            support(sched, hhdm, SESSIOND, "sunlight-sessiond", REMOTE_SESSIOND);
        }
    });
    crate::sched::enter_first_process()
}

pub fn configure_child(child: &mut Process, terminal_identity: bool) {
    if child.ppid == RUNNER && terminal_identity {
        assert_eq!(
            child.fd_table.open(FileHandle::tty_stdin(255), CapRights::new(CapRights::READ), 0),
            Ok(3)
        );
    }
}

fn is_case(p: &Process) -> bool {
    p.ppid == RUNNER && p.name_str() == "native-c.elf"
}

pub fn before_reap(p: &Process) {
    if is_case(p) {
        let fds = (0..256).filter(|&fd| p.fd_table.get(fd).is_some()).count();
        crate::serial_println!(
            "[NATIVE-C-REAP-BEGIN] case={} fds={} file_frames={}",
            CASE.load(Ordering::Acquire), fds, class_frame_count(Class::RamFsFileData)
        );
    }
}

pub fn after_reap(p: &Process, stats: &ReclaimStats) {
    if p.pid == SUPPORT || p.pid == NET {
        if p.pid == SUPPORT {
            SERVICE_EXIT.store(p.exit_code as i64, Ordering::Release);
        }
        crate::serial_println!("[NATIVE-C-SUPPORT-REAP] pid={} name={} exit={} owned_frames={}",
            p.pid, p.name_str(), p.exit_code, crate::PMM.lock().owned_frame_count(p.pid as u32));
    }
    if is_case(p) {
        let owned = crate::PMM.lock().owned_frame_count(p.pid as u32);
        assert_eq!(owned, 0, "native C process-owned frames leaked");
        assert!(p.kernel_stack.is_none() && !p.exit_cleanup_pending);
        assert!((0..256).all(|fd| p.fd_table.get(fd).is_none()));
        crate::serial_println!(
            "[NATIVE-C-REAP-END] case={} exit={} user_frames={} page_tables={} owned_frames={} fds=0 stack=0",
            CASE.load(Ordering::Acquire), p.exit_code, stats.user_frames, stats.page_tables, owned
        );
    }
}

pub fn control(command: u64, argument: u64, output: u64) -> u64 {
    if crate::sched::with_scheduler(|s| s.current_pid()) != RUNNER {
        return u64::MAX;
    }
    match command {
        4 if IDENTITY_TEST => {
            let Some(response) = crate::EXECUTABLE_FILE_REQ.response() else { return u64::MAX };
            let file = response.executable_file();
            let Some(binding) = file.cmdline().split_ascii_whitespace()
                .find_map(|arg| arg.strip_prefix("ssh_owner="))
                .filter(|id| id.len() <= 160) else { return u64::MAX };
            crate::memory::user::copy_to_current(output, binding.as_bytes())
                .map_or(u64::MAX, |()| binding.len() as u64)
        }
        0 => {
            CASE.store(argument as usize, Ordering::Release);
            let (rows, refs) = FdTable::service_description_counts();
            crate::sched::with_scheduler(|s| {
                let mut live = 0;
                let mut pending = 0;
                let mut cleanup = 0;
                let mut futex = 0;
                let mut ipc = 0;
                for task in &s.processes {
                    live += usize::from(task.process_lifetime_live());
                    pending += usize::from(task.child_wait == crate::process::ChildWait::Pending);
                    cleanup += usize::from(task.exit_cleanup_pending);
                    ipc += usize::from(task.pending_call.is_some());
                    futex += usize::from(task.linux_state().is_some_and(|l| l.futex_wait.is_some()));
                }
                crate::serial_println!(
                    "[PROCESS-CHECK] case={} slots={} live={} pending={} cleanup={} ipc={} futex={} heap={}",
                    argument, s.processes.len(), live, pending, cleanup, ipc, futex,
                    crate::memory::heap::heap_stats().allocated
                );
            });
            let private = class_frame_count(Class::UserPrivate);
            // The long-lived Ring 3 harness and services can fault in their
            // own stack pages while launching the first case. Keep raw totals
            // visible and exclude only present leaves of their main stacks.
            #[cfg(feature = "demand_main_stack")]
            let private = crate::sched::with_scheduler(|s| {
                use crate::process::region::RegionBacking;
                use x86_64::structures::paging::Page;
                let h = VirtAddr::new(crate::HHDM_REQ.response().unwrap().offset);
                let mut support = 0u64;
                for task in &s.processes {
                    if task.pid > RUNNER || !task.owns_address_space || !task.process_lifetime_live() {
                        continue;
                    }
                    let vm = &task.address_space;
                    let mut pages = 0u64;
                    for i in 0..vm.region_count() {
                        let Some(r) = vm.region_at(i) else { continue };
                        if !matches!(r.backing, RegionBacking::MainStack { owner, generation }
                            if owner as usize == task.pid && generation == vm.identity().generation)
                        {
                            continue;
                        }
                        for address in (r.start..r.end).step_by(4096) {
                            let page = Page::containing_address(VirtAddr::new(address));
                            // Scheduler lock pins this support VM during the walk.
                            pages += u64::from(unsafe { vm.lookup_entry(page, h) }.is_some());
                        }
                    }
                    crate::serial_println!("[SUPPORT-STACK] pid={} pages={}", task.pid, pages);
                    support += pages;
                }
                crate::serial_println!("[DEMAND-CHECK] private={} support_stack={}", private, support);
                private.checked_sub(support).expect("support stacks exceed private frames")
            });
            let values = [
                class_frame_count(Class::RamFsFileData),
                private,
                class_frame_count(Class::PageTable),
                rows as u64,
                refs as u64,
                crate::process::inet_socket::references() as u64,
            ];
            let mut record = [0; 48];
            for (bytes, value) in record.chunks_exact_mut(8).zip(values) {
                bytes.copy_from_slice(&value.to_le_bytes());
            }
            crate::memory::user::copy_to_current(output, &record).map_or(u64::MAX, |()| 0)
        }
        1 if SERVICE_ELF.is_empty() || SSH_AUTH_TEST => 0,
        1 => SERVICE_EXIT.load(Ordering::Acquire) as u64,
        2 => {
            unsafe {
                x86_64::instructions::port::Port::<u32>::new(0xf4)
                    .write(if argument == 0 { 0x10 } else { 0x11 });
            }
            0
        }
        3 if PROTECTED_STAGING && !cfg!(feature = "vfs_c2j3a_candidate") => {
            crate::sched::with_scheduler(|sched| {
                let index = sched.current_process_index().unwrap();
                sched.processes[index].service_lookup_restrictions =
                    Some(crate::ipc::ServiceCapability::HostKeyAdmin.bit());
            });
            0
        }
        _ => u64::MAX,
    }
}
