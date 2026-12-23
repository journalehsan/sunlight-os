//! One-use Account authorization carried into private VFS child publication.
use super::{CapabilityBroker, CapabilityToken, LaunchAttachment, RecipientIdentity, SessionRef};
use crate::{
    process::{fd_table::FileHandle, Process},
    sched::Scheduler,
};
use sunlight_ipc::{
    accounts::{GrantBinding, Operation},
    runas::Command,
};

pub(crate) struct RunAsLaunch {
    session: LaunchAttachment,
    expires: u64,
}

impl RunAsLaunch {
    pub(crate) fn live(&self, scheduler: &Scheduler, caps: &CapabilityBroker) -> bool {
        let now = crate::timekeeping::global_ticks();
        now < self.expires
            && scheduler.runas_session(scheduler.current_process(), caps)
                == Some(self.session.reference())
            && caps.validate_session_launch(&self.session, now).is_ok()
    }
}

impl Scheduler {
    pub(crate) fn runas_session(
        &self,
        process: &Process,
        caps: &CapabilityBroker,
    ) -> Option<SessionRef> {
        if cfg!(feature = "native_c_guest")
            || !process.runas_frontend
            || !process.native_group_owner()
            || process.is_exiting()
            || process.foreground.cancel != 0
            || process.foreground.forced_exit.is_some()
            || process.uid != 0
            || process.gid != 0
            || !process.vfs_stat_routed
            || !process.vfs_file_routed
            || process.system_allocation
        {
            return None;
        }
        let tab = process.tty_tab?;
        if tab != 0
            || [
                FileHandle::tty_stdin(tab),
                FileHandle::tty_stdout(tab),
                FileHandle::tty_stdout(tab),
            ]
            .into_iter()
            .enumerate()
            .any(|(fd, handle)| {
                process
                    .fd_table
                    .get(fd as i32)
                    .is_none_or(|entry| entry.handle != handle)
            })
        {
            return None;
        }
        let reference = process.account_membership?;
        let session = caps
            .sessions
            .rows
            .iter()
            .find(|row| row.reference == reference)?;
        if caps.active_session_credentials(reference, crate::timekeeping::global_ticks())
            != Some((0, 0))
        {
            return None;
        }
        let live = |identity, role: fn(&Process) -> bool| {
            self.processes.iter().any(|participant| {
                RecipientIdentity::of(participant) == identity
                    && !participant.is_exiting()
                    && role(participant)
            })
        };
        (live(session.registration.recipient, |tty| {
            tty.trusted_tty_session_service
        }) && live(session.owner, |owner| owner.trusted_session_service)
            && live(session.issuer, |issuer| issuer.trusted_auth_broker))
        .then_some(reference)
    }

    pub(crate) fn runas_admit_endpoint(
        &self,
        token: CapabilityToken,
        caps: &CapabilityBroker,
    ) -> bool {
        let Some(reference) = self.runas_session(self.current_process(), caps) else {
            return false;
        };
        caps.token_owner(token, super::super::CapabilityRights::SEND_ONLY)
            .ok()
            .zip(caps.account_session_participants(reference))
            .is_some_and(|((_, endpoint_owner), (_, issuer))| endpoint_owner == issuer.pid)
    }

    pub(crate) fn take_runas(
        &self,
        token: CapabilityToken,
        command: Command,
        caps: &mut CapabilityBroker,
    ) -> Option<(RunAsLaunch, u32, u32)> {
        let process = self.current_process();
        let reference = self.runas_session(process, caps)?;
        let identity = RecipientIdentity::of(process);
        let (_, issuer) = caps.account_session_participants(reference)?;
        let index = caps.account_grants.iter().position(|(candidate, grant)| {
            *candidate == token
                && grant.grant.binding.scope.operation == Operation::RunAsCommand
                && grant
                    .delivery
                    .is_some_and(|delivery| delivery.usable(identity))
        })?;
        let (_, mut entry) = caps.account_grants.swap_remove(index);
        let delivery = entry.delivery?;
        let scope = entry.grant.binding.scope;
        let now = crate::timekeeping::global_ticks();
        if scope.revision != command as u64
            || scope.session != reference.id
            || scope.session_generation != reference.epoch
            || delivery.issuer_pid != issuer.pid
            || delivery.issuer_incarnation != issuer.incarnation
            || delivery.issuer_vm_generation != issuer.vm_generation
            || !entry.grant.consume(
                GrantBinding {
                    pid: process.pid as u64,
                    process_generation: identity.vm_generation,
                    scope,
                },
                now,
            )
        {
            return None;
        }
        let session = caps
            .authorize_inherited_session_launch(reference, now)
            .ok()?;
        Some((
            RunAsLaunch {
                session,
                expires: entry.grant.expires,
            },
            scope.target,
            scope.member,
        ))
    }
}
