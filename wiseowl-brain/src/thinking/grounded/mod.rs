//! Reviewed evidence bindings and proof construction for the Thinking planner.

use alloc::{string::String, vec, vec::Vec};

use wiseowl_index::tokenize::normalize_for_retrieval;
use wiseowl_memory::context::{
    ContextCategory, ContextInsert, ContextItemId, ContextManager, ContextScope,
    ContextSensitivity, ContextTrust,
};

mod plan;
mod proof;
mod question;

use plan::{lower_question, Search};
use proof::{retain_proof, verify_goal};
pub use proof::{Node, Premise, Proof, Rule};
use question::Quantity;
pub(crate) use question::{understand, Question};

use super::*;
use crate::{
    chat::{ChatRetrievalError, KnowledgeRetriever},
    synthesis::{
        CandidateEvidence, Claim, ConceptId, Facet, Knowledge, Modality, Object, Polarity,
        Predicate, Proposition, SupportedClaim,
    },
};

const MAX_ACQUISITION_US: u64 = 1_500_000;
const MAX_CLAIMS: usize = 16;
const MAX_HOPS: usize = 5;
const MAX_SEARCH_OPERATIONS: u16 = 192;
const RAM_SCOPE: &str = "RAM budget";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemoryAmount {
    pub id: u64,
    pub revision: u32,
    pub value: Value,
    pub unit: Unit,
}

pub trait MemoryEvidence: Send + Sync {
    fn ram(&self, owner: u64, label: &str) -> Result<Option<MemoryAmount>, Failure>;
}

/// The explicit personal-memory record shape. No interpretation of free prose.
pub fn personal_ram_record(input: &str) -> Option<(String, Value, Unit)> {
    let (label, amount) = input.split_once('=')?;
    if !label
        .bytes()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, b' ' | b'-' | b'_'))
    {
        return None;
    }
    let label = normalize_for_retrieval(label);
    let label = label.strip_suffix(" ram")?.trim();
    if label.is_empty() || label.len() > 48 || amount.split_whitespace().count() != 2 {
        return None;
    }
    let (value, unit) = english::memory(&amount.trim().to_ascii_lowercase()).ok()?;
    let Value::Number(number) = value else {
        return None;
    };
    if number.numerator < 0 {
        return None;
    }
    Some((label.into(), value, unit))
}

fn edge(p: &Proposition, relationship: Predicate) -> Option<(ConceptId, ConceptId)> {
    if relationship == Predicate::PartOf && p.facet != Facet::Membership {
        return None;
    }
    match p.object {
        Object::Concept(to) if p.predicate == relationship => Some((p.subject, to)),
        _ => None,
    }
}

fn slot(p: &Proposition, subject: ConceptId, predicate: Predicate) -> bool {
    p.subject == subject && p.predicate == predicate
}

fn is_fact(p: &Proposition, subject: ConceptId) -> bool {
    slot(p, subject, Predicate::Holds)
}

fn usable(p: &Proposition) -> bool {
    p.scope.is_some()
        && p.condition.is_none()
        && p.modality == Modality::Asserted
        && p.version.is_none()
}

fn map_retrieval(error: ChatRetrievalError) -> Failure {
    match error {
        ChatRetrievalError::Cancelled => Failure::Cancelled,
        ChatRetrievalError::Timeout => Failure::Timeout,
        ChatRetrievalError::ResourceLimit => Failure::Limit,
        ChatRetrievalError::Failed => Failure::IndexUnavailable,
    }
}

fn read_claims(
    retriever: &mut impl KnowledgeRetriever,
    knowledge: Knowledge,
    candidates: &[&Claim],
) -> Result<Vec<SupportedClaim>, Failure> {
    if candidates.is_empty() {
        return Ok(Vec::new());
    }
    let request = CandidateEvidence::new(knowledge.assertions, candidates).ok_or(Failure::Limit)?;
    let chunks = retriever
        .qualified_evidence(&request.locators)
        .map_err(map_retrieval)?;
    use wiseowl_index::qualified_evidence::{MAX_EVIDENCE_BYTES, MAX_EVIDENCE_CHUNKS};
    if chunks.len() > MAX_EVIDENCE_CHUNKS
        || chunks.iter().map(|chunk| chunk.text.len()).sum::<usize>() > MAX_EVIDENCE_BYTES
    {
        return Err(Failure::Limit);
    }
    let mut missing = Vec::new();
    let mut result = request.select(candidates, &chunks, &mut missing, false);
    result.sort_unstable_by_key(|claim| claim.claim.id);
    Ok(result)
}

fn take_snapshot(
    retriever: &mut impl KnowledgeRetriever,
    knowledge: Knowledge,
    question: &Question,
    run: &mut Execution,
    elapsed: &impl Fn() -> u64,
    checkpoint: &impl Fn() -> Result<(), Failure>,
) -> Result<(Vec<&'static Claim>, Vec<SupportedClaim>), Failure> {
    let mut selected = knowledge
        .claims
        .iter()
        .filter(|claim| question.initial(&claim.proposition))
        .take(MAX_CLAIMS + 1)
        .collect::<Vec<_>>();
    if selected.len() > MAX_CLAIMS {
        return Err(Failure::Limit);
    }
    if selected.is_empty() {
        return Err(match question {
            Question::Traverse { .. } | Question::Establish(_) => Failure::UnknownConclusion,
            _ => Failure::MissingPremise,
        });
    }
    checkpoint()?;
    let mut active = read_claims(retriever, knowledge, &selected)?;
    run.record(Stage::Retrieved, elapsed());
    checkpoint()?;
    // Only verified initial evidence can open the second retrieval round.
    let mut frontier = active
        .iter()
        .filter(|p| {
            usable(&p.claim.proposition) && p.claim.proposition.polarity == Polarity::Positive
        })
        .map(|p| p.claim)
        .collect::<Vec<_>>();
    let initial = selected.len();
    let mut visits = 0;
    for _ in 1..=MAX_HOPS {
        if frontier.is_empty() {
            break;
        }
        let mut next = Vec::new();
        for candidate in knowledge.claims {
            checkpoint()?;
            visits += 1;
            // Keep the compiled metadata scan bounded as the catalog grows.
            if visits > crate::synthesis::MAX_CANDIDATES * MAX_HOPS {
                return Err(Failure::Limit);
            }
            if !selected.contains(&candidate)
                && frontier
                    .iter()
                    .any(|known| question.extend(&candidate.proposition, &known.proposition))
            {
                if selected.len() == MAX_CLAIMS {
                    return Err(Failure::Limit);
                }
                selected.push(candidate);
                if usable(&candidate.proposition)
                    && candidate.proposition.polarity == Polarity::Positive
                {
                    next.push(*candidate);
                }
            }
        }
        frontier = next;
    }
    if selected.len() > initial {
        active.extend(read_claims(retriever, knowledge, &selected[initial..])?);
        active.sort_unstable_by_key(|claim| claim.claim.id);
        run.record(Stage::RetrievedMissing, elapsed());
    }
    checkpoint()?;
    Ok((selected, active))
}

pub(crate) struct GroundedRequest<'a> {
    pub identity: RequestIdentity,
    pub knowledge: Knowledge,
    pub policy: Policy,
    pub wall_us: u64,
    pub scope: ContextScope,
    pub goal: Option<ContextItemId>,
    pub memory: Option<&'a dyn MemoryEvidence>,
}

pub(crate) fn execute_grounded(
    request: GroundedRequest<'_>,
    question: Result<Question, Failure>,
    retriever: &mut impl KnowledgeRetriever,
    context: &mut ContextManager,
    clock: &impl Fn() -> u64,
    cancelled: &impl Fn() -> bool,
) -> Execution {
    let start = clock();
    let elapsed = || clock().saturating_sub(start);
    let deadline = request.wall_us.min(MAX_ACQUISITION_US);
    let checkpoint = || {
        if cancelled() {
            Err(Failure::Cancelled)
        } else if elapsed() >= deadline {
            Err(Failure::Timeout)
        } else {
            Ok(())
        }
    };
    let mut run = Execution::new(request.identity);
    let preparation = (|| {
        let question = question?;
        checkpoint()?;
        run.record(Stage::Understood, elapsed());
        let goal = request.goal.ok_or(Failure::Limit)?;
        let (selected, active) = take_snapshot(
            retriever,
            request.knowledge,
            &question,
            &mut run,
            &elapsed,
            &checkpoint,
        )?;
        let recall = match &question {
            Question::Difference {
                capacity: Quantity::Remembered(label),
                ..
            } => Some(label.as_str()),
            _ => None,
        };
        let read_memory = || match recall {
            Some(label) => request
                .memory
                .ok_or(Failure::MemoryUnavailable)?
                .ram(request.identity.principal, label),
            None => Ok(None),
        };
        let remembered = read_memory()?;
        checkpoint()?;
        let mut search = Search {
            active: &active,
            operations: 0,
            conflict: None,
            checkpoint: &checkpoint,
        };
        let lowered = lower_question(&mut search, &question, request.knowledge, &remembered);
        if matches!(lowered, Err(Failure::Conflict)) {
            checkpoint()?;
            if read_claims(retriever, request.knowledge, &selected)? != active
                || read_memory()? != remembered
            {
                return Err(Failure::EvidenceChanged);
            }
            checkpoint()?;
            run.record(Stage::EvidenceChecked, elapsed());
            if let Some((a, b)) = search.conflict {
                for claim in [a, b].map(|i| &active[i]) {
                    run.conflicts.push(SupportedClaim {
                        claim: claim.claim,
                        evidence: claim.evidence.clone(),
                    });
                }
            }
        }
        let (problem, mut proof) = lowered?;
        let now_ns = clock().saturating_mul(1000);
        let expiry_ns = start.saturating_add(deadline).saturating_mul(1000);
        let ids = retain_proof(&mut proof, context, request.scope, now_ns, expiry_ns, goal)?;
        let verify = || {
            checkpoint()?;
            verify_goal(&question, &proof)?;
            if read_claims(retriever, request.knowledge, &selected)? != active
                || read_memory()? != remembered
            {
                return Err(Failure::EvidenceChanged);
            }
            checkpoint()?;
            let now_ns = clock().saturating_mul(1000);
            for id in core::iter::once(&goal).chain(&ids) {
                let item = context
                    .get(*id, request.scope, now_ns)
                    .map_err(|_| Failure::EvidenceChanged)?;
                if !item.is_pinned() {
                    return Err(Failure::Verification);
                }
            }
            context
                .insert(ContextInsert {
                    category: ContextCategory::VerificationState,
                    scope: request.scope,
                    source_id: 0,
                    source_revision: 0,
                    created_at_ns: now_ns,
                    expires_at_ns: Some(expiry_ns),
                    relevance: u16::MAX,
                    trust: ContextTrust::Derived,
                    sensitivity: ContextSensitivity::Session,
                    dependencies: vec![ids[proof.root]],
                    payload: b"Supporting revisions rechecked".to_vec(),
                })
                .map_err(|_| Failure::Limit)?;
            Ok(true)
        };
        // Move the existing lifecycle into the ordinary typed plan executor.
        let mut execution = execute_bound(
            core::mem::replace(&mut run, Execution::new(request.identity)),
            Ok(problem),
            request.policy,
            &elapsed,
            cancelled,
            verify,
        );
        if execution.result.is_ok() {
            if proof.rule == Rule::Difference
                && matches!(
                    execution.result, Ok(Conclusion { value: Value::Number(value), .. }) if value.numerator >= 0
                )
            {
                execution.candidate = learning::grounded_capacity_candidate(&execution.steps);
            }
            execution.grounded = Some(alloc::boxed::Box::new(proof));
        }
        Ok(execution)
    })();
    match preparation {
        Ok(execution) => execution,
        Err(error) => {
            run.result = Err(error);
            run.record(
                if error == Failure::Cancelled {
                    Stage::Cancelled
                } else {
                    Stage::Failed
                },
                elapsed(),
            );
            run
        }
    }
}
