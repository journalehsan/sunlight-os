use super::*;
use lifecycle::RecoveryReason as Reason;
use sunlight_ipc::supervision as own;
use sunlightd::unit::RestartPolicy;

pub(super) fn trace_now() -> u64 {
    sunlight_ipc::monotonic::monotonic_now_ns().unwrap_or(u64::MAX)
}

pub(super) fn trace_instance(stage: &str, pid: u32, generation: u64) {
    serial_println!("[SM03B1] {} {} {} {}", stage, pid, generation, trace_now());
}

fn names() -> &'static [&'static str] {
    if cfg!(feature = "recovery-dependency-fixtures") {
        &[TIMEZONE, DEPENDENCY_PROVIDER, DEPENDENCY_CLIENT]
    } else {
        &[TIMEZONE]
    }
}

pub(super) fn receive_timeout(services: &ServiceTable, maintenance: u64) -> u64 {
    let pending = names()
        .iter()
        .filter_map(|name| services.find_by_name(name))
        .filter_map(|idx| services.get(idx))
        .filter(|entry| entry.unit.recovery.is_some())
        .filter_map(|entry| match entry.state {
            ServiceState::Restarting { at } => Some(at),
            _ => None,
        })
        .min();
    pending.map_or(maintenance, |at| {
        at.saturating_sub(monotonic_millis()).clamp(1, maintenance)
    })
}

pub(super) fn shutdown() -> bool {
    !matches!(own::query(own::SHUTDOWN_STATE, 0), Some([0, ..]))
}

pub(super) fn register(services: &mut ServiceTable, ep: sunlight_ipc::EndpointId) {
    if cfg!(feature = "timezone-recovery") && own::query(own::SUBSCRIBE_REAP, ep.0).is_none() {
        for name in names() {
            if let Some(entry) = services
                .find_by_name(name)
                .and_then(|idx| services.get_mut(idx))
            {
                if entry.unit.recovery.is_some() {
                    entry.recovery_blocked = true;
                    entry.recovery.blocked = Reason::SettlementUnconfirmed;
                }
            }
        }
    }
}

pub(super) fn changed(services: &mut ServiceTable, spawn_cap: CapabilityToken) {
    let received = trace_now();
    for name in names() {
        if let Some(idx) = services.find_by_name(name) {
            changed_at(services, idx, spawn_cap, received);
        }
    }
    tick(services, spawn_cap);
}

fn changed_at(services: &mut ServiceTable, idx: usize, spawn_cap: CapabilityToken, received: u64) {
    if let Some(pid) = services
        .get(idx)
        .filter(|entry| entry.unit.recovery.is_some())
        .and_then(entry_pid)
    {
        if let ProcessObservation::Exited { code } = observe_service_process(services, idx, pid) {
            if let Some(instance) = services
                .get(idx)
                .filter(|entry| timezone_pilot(&entry.unit))
                .and_then(ServiceEntry::instance)
            {
                serial_println!(
                    "[SM03B1] received {} {} {}",
                    pid,
                    instance.generation,
                    received
                );
            }
            apply_confirmed_exit(services, idx, spawn_cap, Some(code as i32));
        }
    }
    if let Some(entry) = services
        .get_mut(idx)
        .filter(|entry| entry.unit.recovery.is_some())
    {
        if matches!(entry.state, ServiceState::Restarting { .. }) && shutdown() {
            cancel_pending(entry, Reason::Shutdown);
        }
    }
}

fn cancel_pending(entry: &mut ServiceEntry, reason: Reason) {
    entry.recovery.blocked = reason;
    entry.waiting_for_dependencies = false;
    entry.mark_stopped();
    serial_println!("[SM03B] recovery cancelled reason={}", reason as u8);
}

fn schedule(entry: &mut ServiceEntry, reason: Reason, now: u64) {
    let policy = entry.unit.recovery.unwrap();
    entry.recovery.settle_stable(policy, now);
    entry.recovery.record_exit(policy, reason, now);
    let retry = match reason {
        Reason::NormalExit => entry.unit.restart == RestartPolicy::Always,
        Reason::UnexpectedExit | Reason::StartupFailed | Reason::ReadinessTimeout => {
            entry.unit.restart != RestartPolicy::No
        }
        _ => false,
    };
    if reason == Reason::Shutdown {
        entry.recovery.blocked = Reason::Shutdown;
    } else if retry && !entry.enabled {
        entry.recovery.blocked = Reason::Disabled;
    } else if retry {
        if let Some(at) = entry.recovery.retry_at(policy, now) {
            if timezone_pilot(&entry.unit) {
                serial_println!("[SM03B1] schedule {} {}", at - now, trace_now());
            }
            entry.state = ServiceState::Restarting { at };
            serial_println!(
                "[SM03B] scheduled at={} now={} reason={}",
                at,
                now,
                reason as u8
            );
            return;
        }
        serial_println!("[SM03B] restart budget exhausted at={}", now);
    }
}

pub(super) fn startup_failed(entry: &mut ServiceEntry, now: u64) {
    if entry.unit.recovery.is_some() {
        schedule(
            entry,
            if shutdown() {
                Reason::Shutdown
            } else {
                Reason::StartupFailed
            },
            now,
        );
    }
}

pub(super) fn confirmed_exit(
    entry: &mut ServiceEntry,
    status: Option<i32>,
    now: u64,
) -> ExitDisposition {
    let reason = if shutdown() {
        Reason::Shutdown
    } else if entry.recovery.stop_reason == Reason::ReadinessTimeout {
        Reason::ReadinessTimeout
    } else if entry.stop_requested {
        Reason::AdministrativeStop
    } else if entry.readiness == lifecycle::Readiness::Pending {
        Reason::StartupFailed
    } else if status == Some(0) {
        Reason::NormalExit
    } else {
        Reason::UnexpectedExit
    };
    let manual_restart = reason == Reason::AdministrativeStop && entry.restart_after_stop;
    entry.diagnostics.last_exit_status = status;
    entry.waiting_for_dependencies = false;
    if matches!(reason, Reason::StartupFailed | Reason::ReadinessTimeout) {
        entry.mark_readiness_failed(FAILURE_STARTUP, status.unwrap_or_default() as u32);
    }
    entry.mark_stopped();
    if matches!(
        reason,
        Reason::StartupFailed | Reason::UnexpectedExit | Reason::ReadinessTimeout
    ) {
        entry.mark_failed(status.filter(|&code| code != 0).unwrap_or(-1), now);
    }
    schedule(entry, reason, now);
    if manual_restart {
        entry.recovery.reset();
        entry.mark_restarting(now, now);
        return ExitDisposition::Restart;
    }
    ExitDisposition::Stopped
}

pub(super) fn tick(services: &mut ServiceTable, spawn_cap: CapabilityToken) {
    for name in names() {
        if let Some(idx) = services.find_by_name(name) {
            tick_at(services, idx, spawn_cap);
        }
    }
}

fn tick_at(services: &mut ServiceTable, idx: usize, spawn_cap: CapabilityToken) {
    let Some(entry) = services
        .get_mut(idx)
        .filter(|entry| entry.unit.recovery.is_some())
    else {
        return;
    };
    let policy = entry.unit.recovery.unwrap();
    let now = monotonic_millis();
    if let ServiceState::Stopping {
        requested_at,
        timed_out: false,
        ..
    } = entry.state
    {
        if now.saturating_sub(requested_at) >= STOP_DEADLINE_MS {
            entry.mark_stop_timeout(now);
        }
    }
    let ServiceState::Restarting { at } = entry.state else {
        return;
    };
    if entry.recovery_blocked {
        return;
    }
    if !entry.enabled {
        cancel_pending(entry, Reason::Disabled);
        return;
    }
    if now < at {
        return;
    }
    if shutdown() {
        cancel_pending(entry, Reason::Shutdown);
        return;
    }
    if !deps_ready(services, &services.get(idx).unwrap().unit) {
        let entry = services.get_mut(idx).unwrap();
        entry.waiting_for_dependencies = true;
        entry.recovery.blocked = Reason::DependencyUnavailable;
        entry.state = ServiceState::Restarting {
            at: now + policy.initial_ms,
        };
        return;
    }
    let entry = services.get_mut(idx).unwrap();
    entry.waiting_for_dependencies = false;
    if !entry.recovery.record_attempt(policy, now) {
        entry.mark_failed(-1, now);
        entry.recovery.blocked = Reason::BudgetExhausted;
        return;
    }
    entry.recovery.blocked = Reason::None;
    entry.total_restarts = entry.total_restarts.saturating_add(1);
    serial_println!("[SM03B] launch at={} scheduled={}", now, at);
    if timezone_pilot(&entry.unit) {
        serial_println!("[SM03B1] attempt {}", trace_now());
    }
    let _ = spawn_service_at(services, idx, spawn_cap);
}

pub(super) fn readiness_timeout(
    services: &mut ServiceTable,
    idx: usize,
    pid: u32,
    started_at: u64,
) {
    let entry = services.get_mut(idx).unwrap();
    entry.recovery.stop_reason = Reason::ReadinessTimeout;
    entry.mark_stopping(pid, started_at, monotonic_millis(), false);
    if signal_service(services, idx, pid, SIGKILL).is_err() {
        // A concurrent exit can still deliver its receipt and clear this state.
        services
            .get_mut(idx)
            .unwrap()
            .mark_stop_timeout(monotonic_millis());
    }
}

pub(super) fn inspect(entry: &ServiceEntry) -> IpcMsg {
    let now = monotonic_millis();
    let policy = entry.unit.recovery;
    let blocked = match entry.lifecycle_state() {
        lifecycle::State::RecoveryBlocked
            if entry.recovery_blocked
                || matches!(
                    entry.state,
                    ServiceState::Stopping {
                        timed_out: true,
                        ..
                    }
                ) =>
        {
            Reason::SettlementUnconfirmed
        }
        _ => entry.recovery.blocked,
    };
    let (failures, remaining) = policy.map_or((0, 0), |policy| {
        (
            entry.recovery.recent_failures(policy, now),
            entry.recovery.remaining(policy, now),
        )
    });
    let next = match entry.state {
        ServiceState::Restarting { at } => at,
        _ => 0,
    };
    IpcMsg::with_label(REPLY_OK)
        .word(
            0,
            entry.unit.restart as u64
                | ((entry.recovery.last_exit as u64) << 8)
                | ((blocked as u64) << 16)
                | (u64::from(policy.is_some()) << 24),
        )
        .word(1, failures | (remaining << 32))
        .word(2, next)
        .word(3, policy.map_or(0, |value| value.attempts))
}
