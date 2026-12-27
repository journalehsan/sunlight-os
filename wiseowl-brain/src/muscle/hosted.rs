//! Operator-scoped MemoryDB registry. Conversation clients cannot qualify or
//! enable procedures. Enabled snapshots are loaded when Brain starts.

use std::fs::{DirBuilder, OpenOptions};
use std::io;
use std::os::fd::AsRawFd;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};
use std::path::Path;

use wiseowl_memorydb::{Database, DbCaller, DbQuotaConfig};
use wiseowl_muscle::{
    persistence::{PersistenceError, PersistentRegistry},
    Procedure, ProcedureRegistry, QualificationStatus as Status,
};

use crate::thinking::{qualify_candidate, LEARNED_ID};

pub const DIRECTORY_ENV: &str = "WISEOWL_PROCEDURE_DIR";

fn with_registry<T>(
    path: &Path,
    operation: impl FnOnce(&mut PersistentRegistry<wiseowl_memorydb::FsStore>) -> io::Result<T>,
) -> io::Result<T> {
    if !path.is_absolute() {
        return Err(io::Error::other("procedure directory must be absolute"));
    }
    match DirBuilder::new().mode(0o700).create(path) {
        Ok(()) => {}
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
        Err(e) => return Err(e),
    }
    let directory = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW)
        .open(path)?;
    let metadata = directory.metadata()?;
    if metadata.uid() != unsafe { libc::geteuid() } || metadata.mode() & 0o077 != 0 {
        return Err(io::Error::other(
            "procedure directory must be private and operator-owned",
        ));
    }
    if unsafe { libc::flock(directory.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
        return Err(io::Error::last_os_error());
    }
    let database = Database::open_fs(path, DbQuotaConfig::default())
        .map_err(|error| io::Error::other(format!("procedure database: {error:?}")))?;
    let mut registry =
        PersistentRegistry::open(database, DbCaller::admin()).map_err(store_error)?;
    operation(&mut registry)
}

fn store_error(error: PersistenceError) -> io::Error {
    io::Error::other(format!("procedure registry: {error:?}"))
}

pub fn load(path: &Path) -> io::Result<ProcedureRegistry> {
    with_registry(path, |persistent| {
        let mut registry = ProcedureRegistry::reviewed();
        for procedure in persistent.registry().procedures() {
            if procedure.qualification == Status::Enabled && procedure.id == LEARNED_ID {
                let mut candidate = procedure.clone();
                candidate.qualification = Status::Candidate;
                qualify_candidate(&candidate)
                    .map_err(|error| io::Error::other(error.to_string()))?;
                registry
                    .register(procedure.clone())
                    .map_err(|error| io::Error::other(error.to_string()))?;
            }
        }
        Ok(registry)
    })
}

/// Only built-in abstractions have a storage slot. Loading and activation
/// continue to require the independent sequential percentage qualification.
pub fn candidate_slot(id: &str) -> Option<u8> {
    Some(match id {
        LEARNED_ID => 1,
        "thinking-ram-budget-mib-mib-v1" => 2,
        "thinking-ram-budget-mib-gib-v1" => 4,
        "thinking-ram-budget-gib-mib-v1" => 8,
        "thinking-ram-budget-gib-gib-v1" => 16,
        _ => return None,
    })
}

pub fn retain(path: &Path, procedure: Procedure) -> io::Result<&'static str> {
    if procedure.qualification != Status::Candidate || candidate_slot(&procedure.id).is_none() {
        return Err(io::Error::other("unsupported candidate schema"));
    }
    with_registry(path, |registry| match registry.register(procedure) {
        Ok(()) => Ok("candidate retained for review"),
        Err(PersistenceError::Duplicate) => Ok("duplicate already recorded"),
        Err(error) => Err(store_error(error)),
    })
}

pub fn review(path: &Path, action: &str) -> io::Result<String> {
    with_registry(path, |registry| {
        if action == "candidates" {
            return Ok(registry
                .registry()
                .procedures()
                .iter()
                .filter(|p| p.qualification == Status::Candidate)
                .map(|p| format!("{} v{} Candidate", p.id, p.version))
                .collect::<Vec<_>>()
                .join("\n"));
        }
        let procedure = registry
            .registry()
            .procedures()
            .iter()
            .find(|procedure| procedure.id == LEARNED_ID)
            .ok_or_else(|| io::Error::other("no sequential percentage candidate"))?;
        let current = procedure.qualification;
        let next = match (action, current) {
            ("status", _) => {
                return Ok(format!(
                    "{} v{} {current:?}\n{}",
                    procedure.id, procedure.version, procedure.provenance
                ));
            }
            ("validate", Status::Candidate) => {
                qualify_candidate(procedure)
                    .map_err(|error| io::Error::other(error.to_string()))?;
                Status::Validated
            }
            ("enable", Status::Validated) => Status::Enabled,
            ("disable", Status::Enabled) => Status::Validated,
            ("retire", Status::Candidate | Status::Validated | Status::Enabled) => {
                Status::Deprecated
            }
            ("reject", Status::Candidate | Status::Validated) => Status::Rejected,
            _ => return Err(io::Error::other("invalid procedure status transition")),
        };
        registry.set_status(LEARNED_ID, next).map_err(store_error)?;
        Ok(format!(
            "{LEARNED_ID} {current:?} → {next:?}; restart Brain to reload active procedures"
        ))
    })
}
