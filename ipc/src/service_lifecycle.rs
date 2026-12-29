//! Shared vocabulary for the two userspace supervisors and their status clients.

pub const INIT_SERVICES: [&str; 17] = [
    "/sbin/timer_server",
    "/sbin/sunlight-kbd",
    "/sbin/sunbus",
    "/sbin/sunlight-mouse",
    "/sbin/sunlight-usb-mouse",
    "/sbin/sunlight-swapd",
    "/sbin/deviced",
    "/sbin/sunlightd",
    "/sbin/networkd",
    "/sbin/resolved",
    "/sbin/powerd",
    "/sbin/thermald",
    "/sbin/audiod",
    "/sbin/sunlight-display",
    "/sbin/mezzo",
    "/sbin/pty_server",
    "/sbin/net_server",
];

pub fn bootstrap_owned(binary: &str) -> bool {
    matches!(
        binary,
        "sunlight-init" | "init" | "vfs_server" | "tty_server" | "storagectl"
    ) || INIT_SERVICES
        .iter()
        .any(|path| path.rsplit('/').next() == Some(binary))
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Readiness {
    #[default]
    Unknown = 0,
    Pending = 1,
    Ready = 2,
    Failed = 3,
}

impl Readiness {
    pub const fn label(code: u8) -> &'static str {
        match code {
            1 => "pending",
            2 => "ready",
            3 => "failed",
            _ => "unknown",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum State {
    Inactive,
    Starting,
    WaitingForDependencies,
    Ready,
    Stopping,
    Exited,
    Failed,
    RestartPending,
    RecoveryBlocked,
    RunningUnverified,
}

impl State {
    pub const fn label(code: u8) -> &'static str {
        match code {
            0 => "inactive",
            1 => "starting",
            2 => "waiting-for-dependencies",
            3 => "ready",
            4 => "stopping",
            5 => "exited",
            6 => "failed",
            7 => "restart-pending",
            8 => "recovery-blocked",
            9 => "running-unverified",
            _ => "unknown",
        }
    }
}

pub const STATUS: u64 = 12;
pub const DEPENDENCIES: u64 = 13;
pub const LIST: u64 = 14;
pub const RECOVERY: u64 = 15;

#[repr(u8)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RecoveryReason {
    #[default]
    None,
    NormalExit,
    UnexpectedExit,
    AdministrativeStop,
    StartupFailed,
    ReadinessTimeout,
    DependencyUnavailable,
    Shutdown,
    BudgetExhausted,
    SettlementUnconfirmed,
    Disabled,
}

impl RecoveryReason {
    pub const fn label(code: u8) -> &'static str {
        match code {
            1 => "normal exit",
            2 => "unexpected exit",
            3 => "administrative stop",
            4 => "startup failed",
            5 => "readiness timeout",
            6 => "dependency unavailable",
            7 => "system shutdown",
            8 => "restart budget exhausted",
            9 => "settlement unconfirmed",
            10 => "disabled",
            _ => "none",
        }
    }
}

pub const fn inspection_allowed(restrictions: Option<u64>, operation: u64) -> bool {
    use crate::ServiceCapability;
    match restrictions {
        Some(mask)
            if mask & ServiceCapability::ServiceInspect.bit() != 0
                && mask & ServiceCapability::ServiceLifecycle.bit() == 0 =>
        {
            matches!(operation, STATUS | DEPENDENCIES | LIST | RECOVERY)
        }
        _ => true,
    }
}
pub const DEP_END: u64 = 0;
pub const DEP_UNKNOWN_UNIT: u64 = 0xff;
pub const DEP_AFTER: u64 = 1;
pub const DEP_REQUIRES: u64 = 2;
pub const DEP_WANTS: u64 = 3;
pub const DEP_AVAILABLE: u64 = 1 << 8;
pub const DEP_SKIPPED: u64 = 1 << 9;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ServiceCapability;

    #[test]
    fn inspection_does_not_grant_control_or_provider_operations() {
        let inspection = ServiceCapability::ServiceInspect.bit();
        assert!(crate::service_capability_allows_hashed_name(
            inspection,
            crate::name_to_u64("sunlightd"),
        ));
        for operation in [STATUS, DEPENDENCIES, LIST, RECOVERY] {
            assert!(inspection_allowed(Some(inspection), operation));
        }
        for operation in [
            1,
            2,
            3,
            5,
            6,
            7,
            8,
            crate::demand::ACTIVATE,
            crate::supervision::RPC_RECORD,
        ] {
            assert!(!inspection_allowed(Some(inspection), operation));
        }
    }
}
