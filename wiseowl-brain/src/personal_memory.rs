//! Explicit, private personal-memory operations for the host Brain route.

use std::io::{self, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use wiseowl_memory::MemoryId;
use wiseowl_memory::{SourceKind, TrustLevel};
use wiseowl_memorydb::attributes::{
    Attribute, AttributeSet, AttributeValue, BoundedAttributeFilters,
};
use wiseowl_memorydb::protocol::{DbRequest, DbResponse, InsertRequestWire};
use wiseowl_memorydb::provenance::{DerivationKind, LongTermProvenance};
use wiseowl_memorydb::query::{DedupPolicy, MemoryQuery, QueryOrder};
use wiseowl_memorydb::record::{KindMask, LongTermMemoryKind, LongTermRecordState, MemoryScope};

use crate::thinking::{
    grounded::{personal_ram_record, MemoryAmount, MemoryEvidence},
    Failure,
};

const FRAME_LIMIT: usize = 16 * 1024 * 1024;
const RAM_ATTRIBUTE: &str = "reasoning_ram";
const IO_TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PersonalMemoryCommand {
    Remember(String),
    Recall(Option<String>),
    Correct { old: String, new: String },
    Forget(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PersonalMemoryOutcome {
    Saved { id: u64 },
    Recalled(Vec<String>),
    Corrected,
    Forgotten { count: usize },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PersonalMemoryError {
    Unavailable,
    Failed,
    Ambiguous,
    AmbiguousMatch,
    NotFound,
    Invalid,
}

/// Parse only explicit slash commands. Ordinary chat text never reaches this
/// interface and therefore cannot create, read, correct, or delete records.
pub fn parse_command(input: &str) -> Option<PersonalMemoryCommand> {
    let input = input.trim();
    let rest = input.strip_prefix("/remember")?;
    if rest.is_empty() {
        return None;
    }
    if let Some(value) = rest.strip_prefix(' ') {
        let value = value.trim();
        if !value.is_empty() {
            return Some(PersonalMemoryCommand::Remember(value.to_owned()));
        }
    }
    if let Some(value) = rest.strip_prefix(':') {
        let value = value.trim();
        if !value.is_empty() {
            return Some(PersonalMemoryCommand::Remember(value.to_owned()));
        }
    }
    None
}

pub fn parse_recall_command(input: &str) -> Option<PersonalMemoryCommand> {
    let input = input.trim();
    let rest = input.strip_prefix("/recall")?;
    let value = rest.trim();
    Some(PersonalMemoryCommand::Recall(
        (!value.is_empty()).then(|| value.to_owned()),
    ))
}

pub fn parse_correction_command(input: &str) -> Option<PersonalMemoryCommand> {
    let input = input.trim();
    let rest = input.strip_prefix("/correct")?.trim();
    let (old, new) = rest.split_once("=>")?;
    let old = old.trim();
    let new = new.trim();
    if old.is_empty() || new.is_empty() {
        return None;
    }
    Some(PersonalMemoryCommand::Correct {
        old: old.to_owned(),
        new: new.to_owned(),
    })
}

pub fn parse_forget_command(input: &str) -> Option<PersonalMemoryCommand> {
    let input = input.trim();
    let rest = input.strip_prefix("/forget")?.trim();
    (!rest.is_empty()).then(|| PersonalMemoryCommand::Forget(rest.to_owned()))
}

pub fn parse_personal_memory_command(input: &str) -> Option<PersonalMemoryCommand> {
    parse_command(input)
        .or_else(|| parse_recall_command(input))
        .or_else(|| parse_correction_command(input))
        .or_else(|| parse_forget_command(input))
}

pub struct HostPersonalMemory {
    socket: PathBuf,
}

impl HostPersonalMemory {
    pub fn new(socket: impl AsRef<Path>) -> Self {
        Self {
            socket: socket.as_ref().to_path_buf(),
        }
    }

    pub fn execute(
        &self,
        owner: u64,
        command: PersonalMemoryCommand,
    ) -> Result<PersonalMemoryOutcome, PersonalMemoryError> {
        let mut connection = MemoryDbConnection::connect(&self.socket)?;
        match command {
            PersonalMemoryCommand::Remember(value) => {
                let request = insert_request(owner, value.as_bytes().to_vec(), None, 1);
                let tx = connection.begin()?;
                let id = match connection.call(DbRequest::InsertRecord {
                    tx_id: tx,
                    req: request,
                })? {
                    DbResponse::MemoryId(id) => id,
                    _ => return Err(PersonalMemoryError::Failed),
                };
                connection.commit(tx)?;
                Ok(PersonalMemoryOutcome::Saved { id: id.get() })
            }
            PersonalMemoryCommand::Recall(selector) => {
                let records = connection.records(owner)?;
                let values = records
                    .into_iter()
                    .filter(|(_, record)| {
                        selector
                            .as_deref()
                            .map_or(true, |s| contains_bytes(&record.payload, s))
                    })
                    .filter_map(|(_, record)| String::from_utf8(record.payload).ok())
                    .collect();
                Ok(PersonalMemoryOutcome::Recalled(values))
            }
            PersonalMemoryCommand::Correct { old, new } => {
                let records = matching_records(&mut connection, owner, &old)?;
                let Some((id, record)) = unique_record(records)? else {
                    return Err(PersonalMemoryError::NotFound);
                };
                let tx = connection.begin()?;
                let request =
                    insert_request(owner, new.into_bytes(), Some(id), record.revision + 1);
                if !matches!(
                    connection.call(DbRequest::InsertRecord {
                        tx_id: tx,
                        req: request,
                    })?,
                    DbResponse::MemoryId(_)
                ) {
                    let _ = connection.abort(tx);
                    return Err(PersonalMemoryError::Failed);
                }
                connection.commit(tx)?;
                Ok(PersonalMemoryOutcome::Corrected)
            }
            PersonalMemoryCommand::Forget(selector) => {
                let records = matching_records(&mut connection, owner, &selector)?;
                if records.is_empty() {
                    return Err(PersonalMemoryError::NotFound);
                }
                let tx = connection.begin()?;
                for (id, _) in &records {
                    if !matches!(
                        connection.call(DbRequest::Tombstone { tx_id: tx, id: *id })?,
                        DbResponse::Ok
                    ) {
                        let _ = connection.abort(tx);
                        return Err(PersonalMemoryError::Failed);
                    }
                }
                connection.commit(tx)?;
                Ok(PersonalMemoryOutcome::Forgotten {
                    count: records.len(),
                })
            }
        }
    }
}

impl MemoryEvidence for HostPersonalMemory {
    fn ram(&self, owner: u64, label: &str) -> Result<Option<MemoryAmount>, Failure> {
        let unavailable = |_| Failure::MemoryUnavailable;
        let mut connection =
            MemoryDbConnection::connect_with_timeout(&self.socket, Duration::from_millis(100))
                .map_err(unavailable)?;
        let query = MemoryQuery {
            kinds: KindMask::empty().with(LongTermMemoryKind::UserProvidedKnowledge),
            scope: Some(MemoryScope::User),
            owner: Some(owner),
            attributes: BoundedAttributeFilters {
                filters: vec![
                    (
                        "access_class".into(),
                        AttributeValue::Text("personal".into()),
                    ),
                    (RAM_ATTRIBUTE.into(), AttributeValue::Text(label.into())),
                ],
            },
            limit: 3,
            ..MemoryQuery::default()
        };
        let DbResponse::Query(found) = connection
            .call(DbRequest::Query { query })
            .map_err(unavailable)?
        else {
            return Err(Failure::MemoryUnavailable);
        };
        if found.degraded {
            return Err(Failure::MemoryUnavailable);
        }
        match found.ids.as_slice() {
            [] => Ok(None),
            [id] if found.next_cursor.is_none() => {
                let DbResponse::Record(record) = connection
                    .call(DbRequest::Get {
                        id: *id,
                        payload: true,
                    })
                    .map_err(unavailable)?
                else {
                    return Err(Failure::EvidenceChanged);
                };
                if record.owner != owner
                    || record.scope != MemoryScope::User
                    || record.state != LongTermRecordState::Active
                    || record.provenance.source_kind != SourceKind::UserInput
                    || record.provenance.derivation != DerivationKind::UserConfirmed
                    || record.provenance.producer_service != "wiseowl-braind"
                {
                    return Err(Failure::EvidenceChanged);
                }
                let (stored_label, value, unit) = core::str::from_utf8(&record.payload)
                    .ok()
                    .and_then(personal_ram_record)
                    .ok_or(Failure::EvidenceChanged)?;
                if stored_label != label {
                    return Err(Failure::EvidenceChanged);
                }
                Ok(Some(MemoryAmount {
                    id: id.get(),
                    revision: record.revision,
                    value,
                    unit,
                }))
            }
            _ => Err(Failure::Conflict),
        }
    }
}

fn unique_record(
    records: Vec<(MemoryId, wiseowl_memorydb::record::LongTermMemoryRecord)>,
) -> Result<Option<(MemoryId, wiseowl_memorydb::record::LongTermMemoryRecord)>, PersonalMemoryError>
{
    match records.len() {
        0 => Ok(None),
        1 => Ok(records.into_iter().next()),
        _ => Err(PersonalMemoryError::AmbiguousMatch),
    }
}

fn matching_records(
    connection: &mut MemoryDbConnection,
    owner: u64,
    selector: &str,
) -> Result<Vec<(MemoryId, wiseowl_memorydb::record::LongTermMemoryRecord)>, PersonalMemoryError> {
    let records = connection.records(owner)?;
    let exact = records
        .iter()
        .filter(|(_, record)| {
            String::from_utf8_lossy(&record.payload).eq_ignore_ascii_case(selector.trim())
        })
        .cloned()
        .collect::<Vec<_>>();
    if !exact.is_empty() {
        return Ok(exact);
    }
    Ok(records
        .into_iter()
        .filter(|(_, record)| contains_bytes(&record.payload, selector))
        .collect())
}

fn contains_bytes(value: &[u8], selector: &str) -> bool {
    String::from_utf8_lossy(value)
        .to_ascii_lowercase()
        .contains(&selector.trim().to_ascii_lowercase())
}

fn insert_request(
    owner: u64,
    payload: Vec<u8>,
    supersedes: Option<MemoryId>,
    revision: u32,
) -> InsertRequestWire {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos()
        .min(u128::from(u64::MAX)) as u64;
    let mut entries = vec![Attribute {
        key: "access_class".into(),
        value: AttributeValue::Text("personal".into()),
    }];
    if let Some((label, _, _)) = core::str::from_utf8(&payload)
        .ok()
        .and_then(personal_ram_record)
    {
        entries.push(Attribute {
            key: RAM_ATTRIBUTE.into(),
            value: AttributeValue::Text(label),
        });
    }
    InsertRequestWire {
        kind: LongTermMemoryKind::UserProvidedKnowledge as u8,
        scope: MemoryScope::User as u8,
        owner,
        payload,
        provenance: LongTermProvenance {
            source_kind: SourceKind::UserInput,
            source_id: None,
            producer_service: "wiseowl-braind".to_owned(),
            original_memory_ids: Vec::new(),
            parent_lt_ids: Vec::new(),
            insertion_time_ns: now,
            trust: TrustLevel::Untrusted,
            source_content_hash: None,
            external_ref: None,
            derivation: DerivationKind::UserConfirmed,
        },
        confidence: 10_000,
        importance: 500,
        trust: TrustLevel::Untrusted as u8,
        valid_from_ns: None,
        valid_until_ns: None,
        tokens: None,
        attributes: AttributeSet { entries },
        supersedes,
        relationships: Vec::new(),
        dedup: DedupPolicy::ReturnExistingExactPayload,
        id: None,
        revision,
    }
}

struct MemoryDbConnection {
    stream: UnixStream,
}

impl MemoryDbConnection {
    fn connect(path: &Path) -> Result<Self, PersonalMemoryError> {
        Self::connect_with_timeout(path, IO_TIMEOUT)
    }

    fn connect_with_timeout(path: &Path, timeout: Duration) -> Result<Self, PersonalMemoryError> {
        let stream = UnixStream::connect(path).map_err(|_| PersonalMemoryError::Unavailable)?;
        stream
            .set_read_timeout(Some(timeout))
            .and_then(|_| stream.set_write_timeout(Some(timeout)))
            .map_err(|_| PersonalMemoryError::Failed)?;
        let peer =
            wiseowl_platform::peer_credentials(&stream).map_err(|_| PersonalMemoryError::Failed)?;
        if peer.uid != unsafe { libc::geteuid() } {
            return Err(PersonalMemoryError::Unavailable);
        }
        Ok(Self { stream })
    }

    fn begin(&mut self) -> Result<u64, PersonalMemoryError> {
        match self.call(DbRequest::BeginTransaction)? {
            DbResponse::TxId(id) => Ok(id),
            _ => Err(PersonalMemoryError::Failed),
        }
    }

    fn commit(&mut self, tx_id: u64) -> Result<u64, PersonalMemoryError> {
        match self.call(DbRequest::Commit { tx_id })? {
            DbResponse::Sequence(sequence) => Ok(sequence),
            _ => Err(PersonalMemoryError::Failed),
        }
    }

    fn abort(&mut self, tx_id: u64) -> Result<(), PersonalMemoryError> {
        match self.call(DbRequest::Abort { tx_id })? {
            DbResponse::Ok => Ok(()),
            _ => Err(PersonalMemoryError::Failed),
        }
    }

    fn records(
        &mut self,
        owner: u64,
    ) -> Result<Vec<(MemoryId, wiseowl_memorydb::record::LongTermMemoryRecord)>, PersonalMemoryError>
    {
        let query = MemoryQuery {
            kinds: KindMask::empty().with(LongTermMemoryKind::UserProvidedKnowledge),
            scope: Some(MemoryScope::User),
            owner: Some(owner),
            order: QueryOrder::RecencyDesc,
            limit: 64,
            ..MemoryQuery::default()
        };
        let ids = match self.call(DbRequest::Query { query })? {
            DbResponse::Query(result) => result.ids,
            _ => return Err(PersonalMemoryError::Failed),
        };
        let mut records = Vec::with_capacity(ids.len());
        for id in ids {
            match self.call(DbRequest::Get { id, payload: true })? {
                DbResponse::Record(record) => records.push((id, record)),
                DbResponse::Error { .. } => {}
                _ => return Err(PersonalMemoryError::Failed),
            }
        }
        Ok(records)
    }

    fn call(&mut self, request: DbRequest) -> Result<DbResponse, PersonalMemoryError> {
        let mutation = matches!(
            request,
            DbRequest::BeginTransaction
                | DbRequest::InsertRecord { .. }
                | DbRequest::Tombstone { .. }
                | DbRequest::Commit { .. }
                | DbRequest::Abort { .. }
        );
        let body = bincode::serialize(&request).map_err(|_| PersonalMemoryError::Failed)?;
        write_frame(&mut self.stream, &body).map_err(|error| map_io(error, mutation))?;
        let body = read_frame(&mut self.stream).map_err(|error| map_io(error, mutation))?;
        bincode::deserialize(&body).map_err(|_| PersonalMemoryError::Failed)
    }
}

fn map_io(error: io::Error, mutation: bool) -> PersonalMemoryError {
    if mutation
        && matches!(
            error.kind(),
            io::ErrorKind::TimedOut | io::ErrorKind::UnexpectedEof
        )
    {
        PersonalMemoryError::Ambiguous
    } else if matches!(
        error.kind(),
        io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused
    ) {
        PersonalMemoryError::Unavailable
    } else {
        PersonalMemoryError::Failed
    }
}

fn write_frame(stream: &mut UnixStream, body: &[u8]) -> io::Result<()> {
    if body.len() > FRAME_LIMIT {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "frame too large",
        ));
    }
    stream.write_all(&(body.len() as u32).to_le_bytes())?;
    stream.write_all(body)
}

fn read_frame(stream: &mut UnixStream) -> io::Result<Vec<u8>> {
    let mut len = [0u8; 4];
    stream.read_exact(&mut len)?;
    let len = u32::from_le_bytes(len) as usize;
    if len > FRAME_LIMIT {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "frame too large",
        ));
    }
    let mut body = vec![0u8; len];
    stream.read_exact(&mut body)?;
    Ok(body)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_explicit_commands_parse() {
        assert!(matches!(
            parse_personal_memory_command("/remember I prefer tea"),
            Some(PersonalMemoryCommand::Remember(_))
        ));
        assert!(matches!(
            parse_personal_memory_command("/recall tea"),
            Some(PersonalMemoryCommand::Recall(Some(_)))
        ));
        assert!(matches!(
            parse_personal_memory_command("/correct tea => coffee"),
            Some(PersonalMemoryCommand::Correct { .. })
        ));
        assert!(matches!(
            parse_personal_memory_command("/forget tea"),
            Some(PersonalMemoryCommand::Forget(_))
        ));
        assert!(parse_personal_memory_command("Please remember I prefer tea").is_none());
    }
}
