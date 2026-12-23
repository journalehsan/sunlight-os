//! Development-only SSH admission for the ordinary desktop image.
//!
//! This mirrors the isolated `native_c_guest` SSH-2D fixture checks, but binds
//! them to the ordinary sunlightd services: the UAC broker, the Session
//! Manager, the PTY broker and the development SSH worker. Nothing here is
//! compiled into a production image; the `ssh_dev` feature is only enabled by
//! the development runner when `--ssh` is selected.
use crate::ipc::ServiceCapability;
use crate::process::Process;

/// Executable path of the development-only SSH worker service.
pub const SSH_WORKER_PATH: &str = "/sbin/ssh-dev-worker";

/// The development SSH worker is the only process allowed to drive the
/// SSH-2D authorization and shell path. It is a root-launched sunlightd
/// service whose unit grants `authentication`, `session-identity`, `pty`,
/// `vfs` and `host-key-admin` lookups.
pub fn ssh_worker(process: &Process) -> bool {
    process.uid == 0
        && process.service_identity == sunlight_ipc::name_to_u64("ssh-dev-worker")
        && process.service_lookup_restrictions.is_some_and(|mask| {
            mask & ServiceCapability::HostKeyAdmin.bit() != 0
                && mask & ServiceCapability::Authentication.bit() != 0
                && mask & ServiceCapability::SessionIdentity.bit() != 0
                && mask & ServiceCapability::Pty.bit() != 0
        })
}

/// The Session Manager owns the Account session and PTY control role.
pub fn ssh_sessiond(process: &Process) -> bool {
    process.trusted_session_service
}

/// UAC is the trusted authentication broker that reads the SSH policy and
/// mints the short-lived shell proof.
pub fn ssh_auth_account(process: &Process) -> bool {
    process.trusted_auth_broker
}

/// The multiuser PTY broker owns input, output and window dimensions.
pub fn ssh_pty_service(process: &Process) -> bool {
    process.trusted_pty_service
}

pub fn ssh_shell_client(process: &Process) -> bool {
    ssh_worker(process)
}

/// A worker call may only reach the endpoint that owns the requested label.
pub fn ssh_shell_client_call(receiver: &Process, label: u64) -> bool {
    use sunlight_ipc::{accounts::*, PtyMsg};
    if receiver.trusted_auth_broker {
        return label == SSH_KEY_CHECK;
    }
    if receiver.trusted_session_service {
        return (SSH_SHELL_OPEN..=SSH_SHELL_CLOSE).contains(&label);
    }
    if receiver.trusted_pty_service {
        return matches!(label, PtyMsg::READ_MASTER | PtyMsg::WRITE_MASTER);
    }
    true
}

/// Session Manager <-> PTY broker and worker <-> Session Manager shell calls.
pub fn shell_admitted(sender: &Process, receiver: &Process, label: u64) -> bool {
    use sunlight_ipc::accounts::*;
    match label {
        SSH_SHELL_OPEN..=SSH_SHELL_CLOSE => ssh_worker(sender) && ssh_sessiond(receiver),
        SSH_PTY_CREATE => ssh_sessiond(sender) && ssh_pty_service(receiver),
        _ => false,
    }
}

/// UAC -> PTY broker arming and worker -> PTY broker master I/O.
pub fn remote_admitted(sender: &Process, receiver: &Process, label: u64) -> bool {
    use sunlight_ipc::accounts::*;
    receiver.trusted_pty_service
        && if label == SSH_ARM {
            ssh_auth_account(sender)
        } else {
            ssh_shell_client(sender)
        }
}
