//! Unit file parser for .service and .socket files
//! Implements a no-alloc-friendly parser using heapless types

use heapless::{String, Vec};
use sunlight_ipc::ServiceCapability;

pub const MAX_UNITS: usize = 32;

pub type UnitName = String<64>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IdlePolicy {
    pub unload_when_idle: bool,
    pub idle_grace_ms: u64,
    pub shutdown_timeout_ms: u64,
    pub minimum_uptime_ms: u64,
}

impl Default for IdlePolicy {
    fn default() -> Self {
        Self {
            unload_when_idle: false,
            idle_grace_ms: 1_000,
            shutdown_timeout_ms: 1_000,
            minimum_uptime_ms: 1_000,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum ActivationPolicy {
    #[default]
    Resident,
    OnDemand,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ServiceType {
    Simple,
    Oneshot,
    Notify,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum RestartPolicy {
    No,
    OnFailure,
    Always,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LogDest {
    Journal,
    Null,
    Inherit,
}

#[derive(Clone, Debug)]
pub struct EnvPair {
    pub key: String<64>,
    pub value: String<128>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct StorageRights(pub u8);

impl StorageRights {
    pub const READ: u8 = 1 << 0;
    pub const WRITE: u8 = 1 << 1;
    pub const CREATE: u8 = 1 << 2;
    pub const RENAME: u8 = 1 << 3;
    pub const DELETE: u8 = 1 << 4;
    pub const SYNC: u8 = 1 << 5;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StorageRequirements {
    pub persistent: bool,
    pub namespace: String<64>,
    pub temporary: bool,
    pub read_only: Vec<String<96>, 4>,
    pub rights: StorageRights,
    pub quota_bytes: Option<u64>,
    pub requires_state_storage: bool,
    pub recovery: bool,
}

impl Default for StorageRequirements {
    fn default() -> Self {
        Self {
            persistent: false,
            namespace: String::new(),
            temporary: false,
            read_only: Vec::new(),
            rights: StorageRights::default(),
            quota_bytes: None,
            requires_state_storage: false,
            recovery: false,
        }
    }
}

#[derive(Clone, Debug)]
pub struct ServiceUnit {
    // [Unit]
    pub description: String<128>,
    pub after: Vec<UnitName, 8>,
    pub requires: Vec<UnitName, 8>,
    pub wants: Vec<UnitName, 8>,

    // [Service]
    pub service_type: ServiceType,
    pub activation: ActivationPolicy,
    pub idle: IdlePolicy,
    pub exec_start: String<256>,
    pub exec_start_pre: Option<String<256>>,
    pub exec_stop: Option<String<256>>,
    pub restart: RestartPolicy,
    pub restart_sec: u32,
    pub recovery: Option<crate::recovery::RecoveryPolicy>,
    pub environment: Vec<EnvPair, 16>,
    pub environment_file: Option<String<128>>,
    pub user: String<32>,
    pub capability_mask: u64,
    pub working_dir: Option<String<128>>,
    /// Declarative requirements only. The supervisor and VFS still decide
    /// whether the authenticated service may receive the requested scope.
    pub storage: StorageRequirements,
    pub stdout: LogDest,
    pub stderr: LogDest,

    // [Install]
    pub wanted_by: Vec<UnitName, 4>,
}

impl Default for ServiceUnit {
    fn default() -> Self {
        let mut user = String::new();
        let _ = user.push_str("root");

        Self {
            description: String::new(),
            after: Vec::new(),
            requires: Vec::new(),
            wants: Vec::new(),
            service_type: ServiceType::Simple,
            activation: ActivationPolicy::Resident,
            idle: IdlePolicy::default(),
            exec_start: String::new(),
            exec_start_pre: None,
            exec_stop: None,
            restart: RestartPolicy::No,
            restart_sec: 5,
            recovery: None,
            environment: Vec::new(),
            environment_file: None,
            user,
            capability_mask: 0,
            working_dir: None,
            storage: StorageRequirements::default(),
            stdout: LogDest::Journal,
            stderr: LogDest::Journal,
            wanted_by: Vec::new(),
        }
    }
}

#[derive(Clone, Debug)]
pub enum SocketAddr {
    Unix(String<108>),
    Tcp(u16),
}

#[derive(Clone, Debug)]
pub struct SocketUnit {
    // [Unit]
    pub description: String<128>,
    pub after: Vec<UnitName, 4>,

    // [Socket]
    pub listen_stream: SocketAddr,
    pub service: UnitName,

    // [Install]
    pub wanted_by: Vec<UnitName, 4>,
}

impl Default for SocketUnit {
    fn default() -> Self {
        Self {
            description: String::new(),
            after: Vec::new(),
            listen_stream: SocketAddr::Tcp(0),
            service: String::new(),
            wanted_by: Vec::new(),
        }
    }
}

#[derive(Debug)]
pub enum ParseError {
    InvalidSection,
    InvalidKey,
    ValueTooLong,
    TooManyEntries,
}

#[derive(PartialEq, Eq)]
enum Section {
    None,
    Unit,
    Service,
    Storage,
    Socket,
    Install,
}

fn str_to_string<const N: usize>(s: &str) -> String<N> {
    let mut result = String::new();
    let _ = result.push_str(s);
    result
}

/// Parse a .service unit file from a byte buffer
pub fn parse_service_unit(content: &[u8]) -> Result<ServiceUnit, ParseError> {
    let mut unit = ServiceUnit::default();
    let mut section = Section::None;

    let content_str = core::str::from_utf8(content).map_err(|_| ParseError::InvalidKey)?;

    for line in content_str.lines() {
        let line = line.trim();

        // Skip comments and empty lines
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }

        // Section headers
        if line.starts_with('[') && line.ends_with(']') {
            let section_name = &line[1..line.len() - 1];
            section = match section_name {
                "Unit" => Section::Unit,
                "Service" => Section::Service,
                "Storage" => Section::Storage,
                "Install" => Section::Install,
                _ => Section::None,
            };
            continue;
        }

        // Key=Value pairs
        if let Some(eq_pos) = line.find('=') {
            let key = line[..eq_pos].trim();
            let value = line[eq_pos + 1..].trim();

            match section {
                Section::Unit => parse_unit_key(&mut unit, key, value)?,
                Section::Service => parse_service_key(&mut unit, key, value)?,
                Section::Storage => parse_storage_key(&mut unit, key, value)?,
                Section::Install => parse_install_key(&mut unit, key, value)?,
                Section::None | Section::Socket => {}
            }
        }
    }

    if unit.activation == ActivationPolicy::OnDemand
        && (unit.service_type != ServiceType::Notify
            || unit.restart != RestartPolicy::No
            || unit.exec_start.len() > 31
            || !unit.exec_start.starts_with('/')
            || unit.exec_start.ends_with('/')
            || !unit.exec_start.is_ascii()
            || unit
                .exec_start
                .bytes()
                .any(|b| b.is_ascii_whitespace() || b == 0))
    {
        return Err(ParseError::InvalidKey);
    }
    if unit.idle.unload_when_idle && unit.activation != ActivationPolicy::OnDemand {
        return Err(ParseError::InvalidKey);
    }
    if unit.recovery.is_some_and(|policy| !policy.valid())
        || (unit.recovery.is_some()
            && (unit.activation != ActivationPolicy::Resident
                || unit.service_type == ServiceType::Oneshot))
    {
        return Err(ParseError::InvalidKey);
    }
    if unit.storage.persistent != !unit.storage.namespace.is_empty()
        || (unit.storage.requires_state_storage && !unit.storage.persistent)
        || (unit.storage.recovery && !unit.storage.persistent)
    {
        return Err(ParseError::InvalidKey);
    }
    Ok(unit)
}

fn parse_unit_key(unit: &mut ServiceUnit, key: &str, value: &str) -> Result<(), ParseError> {
    match key {
        "Description" => {
            unit.description = str_to_string(value);
        }
        "After" => {
            for dep in value.split_whitespace() {
                unit.after
                    .push(str_to_string(dep))
                    .map_err(|_| ParseError::TooManyEntries)?;
            }
        }
        "Requires" => {
            for dep in value.split_whitespace() {
                unit.requires
                    .push(str_to_string(dep))
                    .map_err(|_| ParseError::TooManyEntries)?;
            }
        }
        "Wants" => {
            for dep in value.split_whitespace() {
                unit.wants
                    .push(str_to_string(dep))
                    .map_err(|_| ParseError::TooManyEntries)?;
            }
        }
        _ => {} // Unknown keys silently ignored
    }
    Ok(())
}

fn parse_service_key(unit: &mut ServiceUnit, key: &str, value: &str) -> Result<(), ParseError> {
    match key {
        "UnloadWhenIdle" => {
            unit.idle.unload_when_idle = match value {
                "yes" => true,
                "no" => false,
                _ => return Err(ParseError::InvalidKey),
            }
        }
        "IdleGraceMs" | "ShutdownTimeoutMs" | "MinimumUptimeMs" => {
            let ms = value.parse::<u64>().map_err(|_| ParseError::InvalidKey)?;
            if !(50..=60_000).contains(&ms) {
                return Err(ParseError::InvalidKey);
            }
            // One cooperative handshake must not monopolize the daemon past
            // D1's five-second readiness budget. Default and maximum are 1 s.
            if key == "ShutdownTimeoutMs" && ms > 1_000 {
                return Err(ParseError::InvalidKey);
            }
            match key {
                "IdleGraceMs" => unit.idle.idle_grace_ms = ms,
                "ShutdownTimeoutMs" => unit.idle.shutdown_timeout_ms = ms,
                _ => unit.idle.minimum_uptime_ms = ms,
            }
        }
        "Activation" => {
            unit.activation = match value {
                "resident" => ActivationPolicy::Resident,
                "on-demand" => ActivationPolicy::OnDemand,
                _ => return Err(ParseError::InvalidKey),
            };
        }
        "Type" => {
            unit.service_type = match value {
                "simple" => ServiceType::Simple,
                "oneshot" => ServiceType::Oneshot,
                "notify" => ServiceType::Notify,
                _ => ServiceType::Simple,
            };
        }
        "ExecStart" => {
            unit.exec_start = str_to_string(value);
        }
        "ExecStartPre" => {
            unit.exec_start_pre = Some(str_to_string(value));
        }
        "ExecStop" => {
            unit.exec_stop = Some(str_to_string(value));
        }
        "Restart" => {
            unit.restart = match value {
                "always" => RestartPolicy::Always,
                "on-failure" => RestartPolicy::OnFailure,
                _ => RestartPolicy::No,
            };
        }
        "RestartSec" => {
            if let Ok(sec) = value.parse::<u32>() {
                unit.restart_sec = sec;
            }
        }
        "RecoveryLimits" => {
            let mut fields = value.split_ascii_whitespace();
            let mut next = || {
                fields
                    .next()
                    .and_then(|field| field.parse().ok())
                    .ok_or(ParseError::InvalidKey)
            };
            unit.recovery = Some(crate::recovery::RecoveryPolicy {
                initial_ms: next()?,
                max_ms: next()?,
                attempts: next()?,
                window_ms: next()?,
                stable_ms: next()?,
            });
            if fields.next().is_some() {
                return Err(ParseError::InvalidKey);
            }
        }
        "Environment" => {
            if let Some(eq_pos) = value.find('=') {
                let env_key = &value[..eq_pos];
                let env_val = &value[eq_pos + 1..];
                unit.environment
                    .push(EnvPair {
                        key: str_to_string(env_key),
                        value: str_to_string(env_val),
                    })
                    .map_err(|_| ParseError::TooManyEntries)?;
            }
        }
        "EnvironmentFile" => {
            unit.environment_file = Some(str_to_string(value));
        }
        "User" => {
            unit.user = str_to_string(value);
        }
        "Capability" => {
            let capability = ServiceCapability::from_str(value).ok_or(ParseError::InvalidKey)?;
            unit.capability_mask |= capability.bit();
        }
        "WorkingDirectory" => {
            unit.working_dir = Some(str_to_string(value));
        }
        "StandardOutput" => {
            unit.stdout = match value {
                "journal" => LogDest::Journal,
                "null" => LogDest::Null,
                "inherit" => LogDest::Inherit,
                _ => LogDest::Journal,
            };
        }
        "StandardError" => {
            unit.stderr = match value {
                "journal" => LogDest::Journal,
                "null" => LogDest::Null,
                "inherit" => LogDest::Inherit,
                _ => LogDest::Journal,
            };
        }
        _ => {}
    }
    Ok(())
}

fn parse_storage_key(unit: &mut ServiceUnit, key: &str, value: &str) -> Result<(), ParseError> {
    match key {
        "Persistent" | "Temporary" | "RequiresStateStorage" | "Recovery" => {
            let enabled = match value {
                "yes" => true,
                "no" => false,
                _ => return Err(ParseError::InvalidKey),
            };
            match key {
                "Persistent" => unit.storage.persistent = enabled,
                "Temporary" => unit.storage.temporary = enabled,
                "RequiresStateStorage" => unit.storage.requires_state_storage = enabled,
                _ => unit.storage.recovery = enabled,
            }
        }
        "Namespace" => {
            if value.is_empty()
                || value.len() > 63
                || !value.bytes().all(|byte| {
                    byte.is_ascii_lowercase() || byte.is_ascii_digit() || b"._-".contains(&byte)
                })
            {
                return Err(ParseError::InvalidKey);
            }
            unit.storage.namespace = str_to_string(value);
        }
        "ReadOnly" => {
            for dependency in value.split_whitespace() {
                if dependency.is_empty() || dependency.len() > 95 || dependency.starts_with('/') {
                    return Err(ParseError::InvalidKey);
                }
                unit.storage
                    .read_only
                    .push(str_to_string(dependency))
                    .map_err(|_| ParseError::TooManyEntries)?;
            }
        }
        "Rights" => {
            let mut rights = 0;
            for right in value.split(',').map(str::trim) {
                rights |= match right {
                    "read" => StorageRights::READ,
                    "write" => StorageRights::WRITE,
                    "create" => StorageRights::CREATE,
                    "rename" => StorageRights::RENAME,
                    "delete" => StorageRights::DELETE,
                    "sync" => StorageRights::SYNC,
                    _ => return Err(ParseError::InvalidKey),
                };
            }
            unit.storage.rights = StorageRights(rights);
        }
        "QuotaBytes" => {
            let quota = value.parse::<u64>().map_err(|_| ParseError::InvalidKey)?;
            if quota == 0 {
                return Err(ParseError::InvalidKey);
            }
            unit.storage.quota_bytes = Some(quota);
        }
        _ => {}
    }
    Ok(())
}

fn parse_install_key(unit: &mut ServiceUnit, key: &str, value: &str) -> Result<(), ParseError> {
    match key {
        "WantedBy" => {
            for target in value.split_whitespace() {
                unit.wanted_by
                    .push(str_to_string(target))
                    .map_err(|_| ParseError::TooManyEntries)?;
            }
        }
        _ => {}
    }
    Ok(())
}

/// Parse a .socket unit file from a byte buffer
pub fn parse_socket_unit(content: &[u8]) -> Result<SocketUnit, ParseError> {
    let mut unit = SocketUnit::default();
    let mut section = Section::None;

    let content_str = core::str::from_utf8(content).map_err(|_| ParseError::InvalidKey)?;

    for line in content_str.lines() {
        let line = line.trim();

        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }

        if line.starts_with('[') && line.ends_with(']') {
            let section_name = &line[1..line.len() - 1];
            section = match section_name {
                "Unit" => Section::Unit,
                "Socket" => Section::Socket,
                "Install" => Section::Install,
                _ => Section::None,
            };
            continue;
        }

        if let Some(eq_pos) = line.find('=') {
            let key = line[..eq_pos].trim();
            let value = line[eq_pos + 1..].trim();

            match section {
                Section::Unit => parse_socket_unit_key(&mut unit, key, value)?,
                Section::Socket => parse_socket_key(&mut unit, key, value)?,
                Section::Install => parse_socket_install_key(&mut unit, key, value)?,
                Section::None | Section::Service | Section::Storage => {}
            }
        }
    }

    Ok(unit)
}

fn parse_socket_unit_key(unit: &mut SocketUnit, key: &str, value: &str) -> Result<(), ParseError> {
    match key {
        "Description" => {
            unit.description = str_to_string(value);
        }
        "After" => {
            for dep in value.split_whitespace() {
                unit.after
                    .push(str_to_string(dep))
                    .map_err(|_| ParseError::TooManyEntries)?;
            }
        }
        _ => {}
    }
    Ok(())
}

fn parse_socket_key(unit: &mut SocketUnit, key: &str, value: &str) -> Result<(), ParseError> {
    match key {
        "ListenStream" => {
            // Try to parse as port number first
            if let Ok(port) = value.parse::<u16>() {
                unit.listen_stream = SocketAddr::Tcp(port);
            } else {
                // Otherwise treat as Unix socket path
                unit.listen_stream = SocketAddr::Unix(str_to_string(value));
            }
        }
        "Service" => {
            unit.service = str_to_string(value);
        }
        _ => {}
    }
    Ok(())
}

fn parse_socket_install_key(
    unit: &mut SocketUnit,
    key: &str,
    value: &str,
) -> Result<(), ParseError> {
    match key {
        "WantedBy" => {
            for target in value.split_whitespace() {
                unit.wanted_by
                    .push(str_to_string(target))
                    .map_err(|_| ParseError::TooManyEntries)?;
            }
        }
        _ => {}
    }
    Ok(())
}

#[cfg(test)]
mod storage_tests {
    use super::{parse_service_unit, StorageRights};

    #[test]
    fn parses_storage_requirements_without_granting_authority() {
        let unit = parse_service_unit(
            b"[Service]\nExecStart=/sbin/example\n[Storage]\nPersistent=yes\nNamespace=example\nTemporary=yes\nReadOnly=certs trust\nRights=read,write,create,sync\nQuotaBytes=4096\nRequiresStateStorage=yes\nRecovery=yes\n",
        )
        .unwrap();
        assert!(unit.storage.persistent);
        assert_eq!(unit.storage.namespace, "example");
        assert_eq!(unit.storage.read_only.len(), 2);
        assert_eq!(
            unit.storage.rights.0,
            StorageRights::READ
                | StorageRights::WRITE
                | StorageRights::CREATE
                | StorageRights::SYNC
        );
        assert_eq!(unit.storage.quota_bytes, Some(4096));
        assert!(unit.storage.requires_state_storage);
        assert!(unit.storage.recovery);
    }

    #[test]
    fn rejects_namespace_without_persistent_storage() {
        assert!(parse_service_unit(
            b"[Service]\nExecStart=/sbin/example\n[Storage]\nNamespace=example\n"
        )
        .is_err());
    }
}
