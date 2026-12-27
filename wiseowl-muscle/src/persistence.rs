//! MemoryDB adapter for reviewed procedural definitions.
//!
//! The procedure payload is a versioned, bounded wire format.  MemoryDB owns
//! WAL, segment sealing, scope checks, and recovery; this module owns only the
//! procedure schema and lifecycle policy.

use alloc::vec::Vec;

use wiseowl_memory::{SourceKind, TrustLevel};
use wiseowl_memorydb::{
    attributes::AttributeSet,
    database::DurableStore,
    provenance::{DerivationKind, LongTermProvenance},
    query::{MemoryQuery, QueryOrder},
    record::{KindMask, LongTermMemoryKind, MemoryScope},
    Database, DbCaller, DedupPolicy, InsertRequest,
};

use crate::{
    decode_procedure, encode_procedure, MuscleError, Procedure, ProcedureRegistry,
    QualificationStatus,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PersistenceError {
    Database,
    Duplicate,
    InvalidProcedure,
}

pub struct PersistentRegistry<S: DurableStore> {
    database: Database<S>,
    caller: DbCaller,
    registry: ProcedureRegistry,
    ids: Vec<wiseowl_memory::MemoryId>,
}

impl<S: DurableStore> PersistentRegistry<S> {
    pub fn open(mut database: Database<S>, caller: DbCaller) -> Result<Self, PersistenceError> {
        let query = MemoryQuery {
            kinds: KindMask::empty().with(LongTermMemoryKind::Procedure),
            scope: Some(MemoryScope::System),
            order: QueryOrder::IdAsc,
            limit: 64,
            ..MemoryQuery::default()
        };
        let page = database
            .query(&caller, query)
            .map_err(|_| PersistenceError::Database)?;
        let mut registry = ProcedureRegistry::empty();
        let mut ids = Vec::new();
        for id in page.ids {
            let record = database
                .get_record(&caller, id, true)
                .map_err(|_| PersistenceError::Database)?;
            let procedure = decode_procedure(&record.payload)
                .map_err(|_| PersistenceError::InvalidProcedure)?;
            registry
                .register(procedure)
                .map_err(|_| PersistenceError::InvalidProcedure)?;
            ids.push(id);
        }
        Ok(Self {
            database,
            caller,
            registry,
            ids,
        })
    }

    pub fn registry(&self) -> &ProcedureRegistry {
        &self.registry
    }
    pub fn registry_mut(&mut self) -> &mut ProcedureRegistry {
        &mut self.registry
    }
    pub fn database(&self) -> &Database<S> {
        &self.database
    }

    pub fn register(&mut self, procedure: Procedure) -> Result<(), PersistenceError> {
        if self
            .registry
            .procedures()
            .iter()
            .any(|existing| existing.id == procedure.id)
        {
            return Err(PersistenceError::Duplicate);
        }
        if self.registry.procedures().len() >= crate::MAX_PROCEDURES {
            return Err(PersistenceError::InvalidProcedure);
        }
        let payload =
            encode_procedure(&procedure).map_err(|_| PersistenceError::InvalidProcedure)?;
        // The database write is the promotion barrier. A failed write never
        // enters the in-memory executable registry.
        let id = self
            .database
            .insert_one(&self.caller, request(payload, &procedure))
            .map_err(|_| PersistenceError::Database)?;
        self.registry
            .register(procedure)
            .map_err(|_| PersistenceError::InvalidProcedure)?;
        self.ids.push(id);
        Ok(())
    }

    pub fn replace(&mut self, procedure: Procedure) -> Result<(), PersistenceError> {
        let old_index = self
            .registry
            .procedures()
            .iter()
            .position(|p| p.id == procedure.id)
            .ok_or(PersistenceError::InvalidProcedure)?;
        if procedure.version <= self.registry.procedures()[old_index].version {
            return Err(PersistenceError::InvalidProcedure);
        }
        let payload =
            encode_procedure(&procedure).map_err(|_| PersistenceError::InvalidProcedure)?;
        let old_id = self.ids.get(old_index).copied();
        let mut req = request(payload, &procedure);
        req.supersedes = old_id;
        req.revision = procedure.version as u32;
        let id = self
            .database
            .insert_one(&self.caller, req)
            .map_err(|_| PersistenceError::Database)?;
        self.registry
            .replace(procedure)
            .map_err(|_| PersistenceError::InvalidProcedure)?;
        self.ids[old_index] = id;
        Ok(())
    }

    pub fn set_status(
        &mut self,
        id: &str,
        status: QualificationStatus,
    ) -> Result<(), PersistenceError> {
        let mut procedure = self
            .registry
            .procedures()
            .iter()
            .find(|p| p.id == id)
            .cloned()
            .ok_or(PersistenceError::InvalidProcedure)?;
        procedure.qualification = status;
        procedure.version = procedure.version.saturating_add(1);
        self.replace(procedure)
    }

    pub fn into_parts(self) -> (Database<S>, ProcedureRegistry) {
        (self.database, self.registry)
    }
}

fn request(payload: Vec<u8>, procedure: &Procedure) -> InsertRequest {
    InsertRequest {
        kind: LongTermMemoryKind::Procedure,
        scope: MemoryScope::System,
        owner: 0,
        payload,
        provenance: LongTermProvenance {
            source_kind: SourceKind::SystemGenerated,
            source_id: None,
            producer_service: "wiseowl-muscle".into(),
            original_memory_ids: Vec::new(),
            parent_lt_ids: Vec::new(),
            insertion_time_ns: 1,
            trust: TrustLevel::SystemDerived,
            source_content_hash: None,
            external_ref: Some(procedure.provenance.clone()),
            derivation: DerivationKind::ToolVerified,
        },
        confidence: if procedure.qualification == QualificationStatus::Enabled {
            10_000
        } else {
            5_000
        },
        importance: 5_000,
        trust: TrustLevel::SystemDerived,
        valid_from_ns: None,
        valid_until_ns: None,
        tokens: None,
        attributes: AttributeSet::default(),
        supersedes: None,
        relationships: Vec::new(),
        dedup: DedupPolicy::ReturnExistingExactPayload,
        id: None,
        revision: u32::from(procedure.version),
    }
}

impl From<MuscleError> for PersistenceError {
    fn from(_: MuscleError) -> Self {
        Self::InvalidProcedure
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wiseowl_memorydb::{Database, MemoryStore};

    #[test]
    fn reviewed_definition_survives_memorydb_restart() {
        let quotas = wiseowl_memorydb::DbQuotaConfig::default();
        let db = Database::open_memory(quotas.clone()).unwrap();
        let mut registry = PersistentRegistry::open(db, DbCaller::admin()).unwrap();
        registry
            .register(ProcedureRegistry::reviewed().procedures()[0].clone())
            .unwrap();
        let (db, _) = registry.into_parts();
        let store: MemoryStore = db.into_store();
        let db = Database::open_with_store(store, quotas).unwrap();
        let restored = PersistentRegistry::open(db, DbCaller::admin()).unwrap();
        assert_eq!(restored.registry().procedures().len(), 1);
        assert_eq!(restored.registry().procedures()[0].id, "percentage-of");
    }
}
