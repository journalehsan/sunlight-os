//! Brain-facing facade for the single Wise Owl procedural-memory subsystem.

pub use wiseowl_muscle::{Discovery, ExecutionResult, MuscleError, ProcedureRegistry};

pub fn reviewed_registry() -> ProcedureRegistry {
    ProcedureRegistry::reviewed()
}

#[cfg(feature = "host")]
pub mod hosted;
