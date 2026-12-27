use super::{CapabilityBroker, RecipientIdentity};
use crate::{process::Process, sched::Scheduler};
use sunlight_ipc::vfs_consent::{Identity, Peer};

impl Scheduler {
    pub(crate) fn vfs_consent_peer(&self, kind: u64, pid: u64) -> Option<Identity> {
        let observer = self.current_process();
        let observer_id = RecipientIdentity::of(observer);
        if observer.is_exiting() || observer_id.incarnation == 0 || observer_id.vm_generation == 0 {
            return None;
        }
        if cfg!(feature = "native_uac_gui")
            && observer.trusted_auth_broker
            && (kind == Peer::GraphicalReviewer as u64 || kind == Peer::InspectDisplay as u64)
        {
            let pid = usize::try_from(pid).ok()?;
            let display = if kind == Peer::GraphicalReviewer as u64 {
                self.grant_requester_for_role(pid, true)?
            } else {
                self.processes.iter().find(|peer| peer.pid == pid)?
            };
            let display_id = RecipientIdentity::of(display);
            #[cfg(feature = "uac_gui_lifecycle_test")]
            if kind == Peer::GraphicalReviewer as u64 {
                use core::sync::atomic::{AtomicU64, Ordering};
                static LAST: AtomicU64 = AtomicU64::new(0);
                let now = crate::timekeeping::global_ticks();
                if now.saturating_sub(LAST.load(Ordering::Relaxed)) >= 50 {
                    LAST.store(now, Ordering::Relaxed);
                    let broker = crate::capability::CAP_BROKER.lock();
                    let receipts: usize = broker
                        .sessions
                        .rows
                        .iter()
                        .map(|row| row.requests.len())
                        .sum();
                    crate::serial_println!("[GUI-01B] inventory ticks={} sessions={} receipts={} grants={} auth={} endpoints={} caps={} shm={} display_maps={} uac_maps={}",
                        now, broker.sessions.rows.len(), receipts, broker.account_grants.len(),
                        broker.auth_session_grants.len(), broker.endpoints.len(), broker.capabilities.len(),
                        broker.shared_region_count(), display.mapped_shared.len(), observer.mapped_shared.len());
                }
            }
            if display.uid != 0
                || !display.trusted_display_service
                || display.is_exiting()
                || display_id.incarnation == 0
                || display_id.vm_generation == 0
                || !crate::memory::security::framebuffer_authorized(
                    pid,
                    &crate::capability::CAP_BROKER.lock(),
                )
            {
                return None;
            }
            return Some(Identity {
                pid: pid as u64,
                incarnation: display_id.incarnation,
                image_generation: display_id.vm_generation,
                observer_incarnation: observer_id.incarnation,
                ..Identity::default()
            });
        }
        let (issuer, requester) = match kind {
            value if value == Peer::Relay as u64 => {
                let reply = observer.ipc_reply_target?;
                let uac =
                    self.grant_requester_for_role(reply.call.pid, observer.trusted_vfs_service)?;
                if !uac.trusted_auth_broker || !crate::ipc::reply_target_is_live(reply, self) {
                    return None;
                }
                let upstream = uac.ipc_reply_target?;
                if !crate::ipc::reply_target_is_live(upstream, self) {
                    return None;
                }
                let requester = self
                    .processes
                    .iter()
                    .find(|process| process.pid == upstream.call.pid)?;
                (uac, requester)
            }
            value if value == Peer::Inspect as u64 && observer.trusted_auth_broker => (
                observer,
                self.processes
                    .iter()
                    .find(|process| process.pid as u64 == pid)?,
            ),
            value if value == Peer::Requester as u64 || value == Peer::Reviewer as u64 => {
                let requester = self.grant_requester_for_role(
                    usize::try_from(pid).ok()?,
                    observer.trusted_auth_broker,
                )?;
                if !crate::ipc::reply_target_is_live(observer.ipc_reply_target?, self) {
                    return None;
                }
                (observer, requester)
            }
            _ => return None,
        };
        let caps = crate::capability::CAP_BROKER.lock();
        if kind == Peer::Reviewer as u64 && self.runas_session(requester, &caps).is_none() {
            return None;
        }
        self.consent_identity(requester, RecipientIdentity::of(issuer), observer_id, &caps)
    }

    fn consent_identity(
        &self,
        process: &Process,
        issuer: RecipientIdentity,
        observer: RecipientIdentity,
        caps: &CapabilityBroker,
    ) -> Option<Identity> {
        let image = RecipientIdentity::of(process);
        if !process.runas_frontend
            || process.is_exiting()
            || !process.native_group_owner()
            || process.foreground.cancel != 0
            || process.foreground.forced_exit.is_some()
            || !process.vfs_file_routed
            || !process.vfs_stat_routed
            || process.system_allocation
            || image.incarnation == 0
            || image.vm_generation == 0
        {
            return None;
        }
        let reference = process.account_membership?;
        let row = caps
            .sessions
            .rows
            .iter()
            .find(|row| row.reference == reference)?;
        let live = |identity, role: fn(&Process) -> bool| {
            self.processes.iter().any(|peer| {
                RecipientIdentity::of(peer) == identity && !peer.is_exiting() && role(peer)
            })
        };
        if row.issuer != issuer
            || !live(issuer, |peer| peer.trusted_auth_broker)
            || !live(row.owner, |peer| peer.trusted_session_service)
            || !live(row.registration.recipient, |peer| {
                peer.trusted_tty_session_service
            })
            || caps.active_session_credentials(reference, crate::timekeeping::global_ticks())
                != Some((process.uid, process.gid))
        {
            return None;
        }
        Some(Identity {
            pid: process.pid as u64,
            incarnation: image.incarnation,
            image_generation: image.vm_generation,
            uid: u64::from(process.uid),
            gid: u64::from(process.gid),
            session: reference.id,
            epoch: reference.epoch,
            revision: row.launch_revision,
            observer_incarnation: observer.incarnation,
        })
    }
}
