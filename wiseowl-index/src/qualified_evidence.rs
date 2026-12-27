//! Bounded, revision-pinned reads of qualified source evidence.

use alloc::{string::String, vec, vec::Vec};

use wiseowl_memory::MemoryId;
use wiseowl_memorydb::{
    attributes::{AttributeValue, BoundedAttributeFilters},
    query::{MemoryQuery, SourceQuery},
    record::LongTermRecordState,
};

use crate::{
    caps::IndexCapability,
    digest::digest_bytes,
    service::{IndexCaller, IndexerService},
    source::SourceState,
    IndexError, IndexMemoryDb,
};

pub const MAX_EVIDENCE_CHUNKS: usize = 8;
pub const MAX_EVIDENCE_BYTES: usize = 64 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "host", derive(serde::Serialize, serde::Deserialize))]
pub struct EvidenceLocator {
    pub document_id: String,
    pub source_digest: String,
    pub heading: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "host", derive(serde::Serialize, serde::Deserialize))]
pub struct QualifiedChunk {
    pub locator: u8,
    pub source_id: u64,
    pub source_revision: u32,
    pub memory_id: u64,
    pub ordinal: u32,
    pub chunk_digest: String,
    pub source_path: String,
    pub text: String,
}

impl<B: IndexMemoryDb> IndexerService<B> {
    pub fn qualified_evidence(
        &mut self,
        caller: &IndexCaller,
        locators: &[EvidenceLocator],
    ) -> Result<Vec<QualifiedChunk>, IndexError> {
        caller.caps.require(IndexCapability::SearchLexical)?;
        if locators.len() > MAX_EVIDENCE_CHUNKS
            || locators.iter().any(|key| {
                key.document_id.len() > 64
                    || key.heading.len() > 240
                    || key.source_digest.len() != 64
            })
        {
            return Err(IndexError::InvalidRequest("qualified evidence bounds"));
        }

        self.refresh_memorydb_health();
        if !self.health().memorydb_ready() {
            return Err(IndexError::DatabaseUnavailable);
        }
        let mut chunks = Vec::new();
        let mut total_bytes = 0;
        for (locator, key) in locators.iter().enumerate() {
            // A document ID must resolve to one eligible source within the caller's roots.
            let mut matching = self
                .qualified_roots
                .values()
                .flatten()
                .filter(|entry| entry.document_id == key.document_id)
                .filter_map(|entry| {
                    let source = self.state.sources.get(&entry.source_id)?;
                    (source.owner == caller.owner
                        && source.state == SourceState::Indexed
                        && source.pending_import.is_none()
                        && source.content_digest == entry.digest)
                        .then_some(source)
                });
            let Some(source) = matching.next() else {
                continue;
            };
            if matching.next().is_some() || source.content_digest.to_hex() != key.source_digest {
                continue;
            }

            let remaining = MAX_EVIDENCE_CHUNKS - chunks.len();
            let query = MemoryQuery {
                owner: Some(source.owner),
                scope: Some(source.scope),
                source: Some(SourceQuery {
                    source_id: Some(source.source_id),
                    source_content_hash: None,
                }),
                attributes: BoundedAttributeFilters {
                    filters: vec![
                        (
                            "record_role".into(),
                            AttributeValue::Text("document_chunk".into()),
                        ),
                        (
                            "heading_path".into(),
                            AttributeValue::Text(key.heading.clone()),
                        ),
                        (
                            "source_revision".into(),
                            AttributeValue::Unsigned(source.source_revision.into()),
                        ),
                    ],
                },
                limit: (remaining + 1) as u32,
                ..Default::default()
            };
            let page = self.backend.query(query)?;
            if page.degraded || page.next_cursor.is_some() || page.ids.len() > remaining {
                return Err(IndexError::QuotaExceeded("qualified evidence chunks"));
            }
            if page.ids.is_empty() {
                continue;
            }
            let Some(doc_id) = source
                .document_memory_id
                .and_then(|id| MemoryId::from_raw(id).ok())
            else {
                continue;
            };
            let doc = self.backend.get_record(doc_id, false)?;
            if doc.state != LongTermRecordState::Active
                || doc.provenance.source_id != Some(source.source_id)
                || doc.owner != source.owner
                || doc.scope != source.scope
                || doc.revision != source.source_revision
                || !matches!(doc.attributes.get("content_digest"),
                    Some(AttributeValue::Text(digest)) if digest == &key.source_digest)
            {
                continue;
            }
            for id in page.ids {
                let record = self.backend.get_record(id, true)?;
                if record.state != LongTermRecordState::Active
                    || record.provenance.source_id != Some(source.source_id)
                    || record.owner != source.owner
                    || record.scope != source.scope
                    || !record.provenance.parent_lt_ids.contains(&doc_id)
                    || !query_attributes_match(
                        &record.attributes,
                        &key.heading,
                        source.source_revision,
                    )
                {
                    continue;
                }
                let Some(AttributeValue::Unsigned(ordinal)) =
                    record.attributes.get("chunk_ordinal")
                else {
                    continue;
                };
                let Some(AttributeValue::Text(digest)) = record.attributes.get("content_digest")
                else {
                    continue;
                };
                total_bytes += record.payload.len();
                if total_bytes > MAX_EVIDENCE_BYTES {
                    return Err(IndexError::QuotaExceeded("qualified evidence bytes"));
                }
                if digest_bytes(&record.payload).to_hex() != *digest {
                    return Err(IndexError::InvalidValue("qualified chunk digest"));
                }
                let text =
                    String::from_utf8(record.payload).map_err(|_| IndexError::InvalidUtf8)?;
                chunks.push(QualifiedChunk {
                    locator: locator as u8,
                    source_id: source.source_id.get(),
                    source_revision: source.source_revision,
                    memory_id: id.get(),
                    ordinal: *ordinal as u32,
                    chunk_digest: digest.clone(),
                    source_path: source.relative_path.clone(),
                    text,
                });
            }
        }
        Ok(chunks)
    }
}

fn query_attributes_match(
    attrs: &wiseowl_memorydb::attributes::AttributeSet,
    heading: &str,
    revision: u32,
) -> bool {
    matches!(attrs.get("heading_path"), Some(AttributeValue::Text(value)) if value == heading)
        && matches!(attrs.get("source_revision"), Some(AttributeValue::Unsigned(value)) if *value == u64::from(revision))
}
