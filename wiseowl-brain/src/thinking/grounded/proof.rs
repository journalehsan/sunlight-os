//! Proof provenance, semantic verification and ContextManager leases.

#[cfg(test)]
use super::RAM_SCOPE;
use super::{edge, usable, MemoryAmount, Quantity, Question};
use crate::synthesis::{Attachment, ConceptId, Polarity, Predicate, SupportedClaim};
#[cfg(test)]
use crate::thinking::number;
use crate::thinking::{Failure, Unit, MAX_NODES};
use alloc::{format, string::String, vec, vec::Vec};
use wiseowl_logic::Value;
use wiseowl_memory::context::{
    ContextCategory, ContextInsert, ContextItemId, ContextManager, ContextScope,
    ContextSensitivity, ContextTrust,
};

#[derive(Debug)]
pub enum Premise {
    Qualified(SupportedClaim),
    Remembered { label: String, record: MemoryAmount },
    Assumption { value: Value, unit: Unit },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rule {
    Conjunction,
    StartupAncestry,
    ScopedDependency,
    ComponentMembership,
    ModusPonens,
    Difference,
    Compare,
    CapacityConstraint,
}

impl Rule {
    pub fn label(self) -> &'static str {
        match self {
            Self::Conjunction => "Conjunction",
            Self::StartupAncestry => "Startup ancestry",
            Self::ScopedDependency => "Explicit dependency composition",
            Self::ComponentMembership => "Scoped component membership",
            Self::ModusPonens => "Forward implication",
            Self::Difference => "Subtract reservation from capacity",
            Self::Compare => "Compare capacities",
            Self::CapacityConstraint => "Check reservation against capacity",
        }
    }
}

#[derive(Debug)]
pub enum Node {
    Input(Premise),
    Derived {
        rule: Rule,
        left: usize,
        right: usize,
    },
}

#[derive(Debug)]
pub struct Proof {
    pub nodes: Vec<Node>,
    pub root: usize,
    pub rule: Rule,
    pub subject: &'static str,
    pub object: &'static str,
    pub scope: &'static str,
    pub retained_items: u32,
    pub retained_bytes: u64,
    pub search_operations: u16,
    pub conditional: bool,
}

impl Proof {
    pub fn sources(&self) -> impl Iterator<Item = &Attachment> {
        self.nodes.iter().flat_map(|node| match node {
            Node::Input(Premise::Qualified(claim)) => claim.evidence.as_slice(),
            _ => &[],
        })
    }

    pub fn premises(&self) -> impl Iterator<Item = &Premise> {
        self.nodes.iter().filter_map(|node| match node {
            Node::Input(input) => Some(input),
            _ => None,
        })
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Meaning {
    Fact(ConceptId),
    Edge(Predicate, ConceptId, ConceptId),
    Set(u8),
    Amount(Predicate, Option<ConceptId>),
    Result(Rule),
}

/// Replay the semantic joins over the proof graph. Logic separately verifies
/// the actual numeric result. A Boolean success from Logic alone is not a
/// certificate that the evidence implies the requested meaning.
pub(super) fn verify_goal(question: &Question, proof: &Proof) -> Result<(), Failure> {
    let bad = Failure::Verification;
    let mut meanings = [None; MAX_NODES];
    let mut dependencies = [0u16; MAX_NODES];
    for (index, node) in proof.nodes.iter().enumerate() {
        let own = 1u16.checked_shl(index as u32).ok_or(bad)?;
        let (meaning, deps) = match node {
            Node::Input(Premise::Qualified(claim)) => {
                let p = claim.claim.proposition;
                if !usable(&p)
                    || p.scope != Some(proof.scope)
                    || p.polarity != Polarity::Positive
                    || claim.evidence.is_empty()
                    || claim.evidence.iter().any(|a| {
                        a.revision == 0
                            || a.source_id == 0
                            || a.memory_id == 0
                            || a.byte_start >= a.byte_end
                            || a.chunk_digest.len() != 64
                    })
                {
                    return Err(bad);
                }
                let meaning = match p.predicate {
                    Predicate::Holds => match question {
                        Question::All(ids) => Meaning::Set(
                            1 << ids.iter().position(|&id| id == p.subject).ok_or(bad)?,
                        ),
                        _ => Meaning::Fact(p.subject),
                    },
                    Predicate::Capacity | Predicate::Reservation => {
                        Meaning::Amount(p.predicate, Some(p.subject))
                    }
                    ptype => {
                        let (from, to) = edge(&p, ptype).ok_or(bad)?;
                        Meaning::Edge(ptype, from, to)
                    }
                };
                (meaning, own)
            }
            Node::Input(Premise::Remembered { record, .. })
                if record.id > 0 && record.revision > 0 =>
            {
                (Meaning::Amount(Predicate::Capacity, None), own)
            }
            Node::Input(Premise::Assumption { .. }) => {
                (Meaning::Amount(Predicate::Capacity, None), own)
            }
            Node::Input(_) => return Err(bad),
            Node::Derived { left, right, rule } => {
                if *left >= index || *right >= index || left == right {
                    return Err(bad);
                }
                use Meaning::*;
                let a = meanings[*left].ok_or(bad)?;
                let b = meanings[*right].ok_or(bad)?;
                let meaning = match (rule, a, b) {
                    (Rule::Conjunction, Set(a), Set(b)) if a & b == 0 => Set(a | b),
                    (Rule::ModusPonens, Fact(a), Edge(Predicate::Implies, b, result))
                        if a == b && a != result =>
                    {
                        Fact(result)
                    }
                    (rule, Edge(relation, a, middle), Edge(next, other, b))
                        if middle == other
                            && a != b
                            && relation == next
                            && matches!(
                                (rule, relation),
                                (Rule::StartupAncestry, Predicate::Starts)
                                    | (Rule::ScopedDependency, Predicate::DependsOn)
                                    | (Rule::ComponentMembership, Predicate::PartOf)
                            ) =>
                    {
                        Edge(relation, a, b)
                    }
                    (
                        Rule::Difference,
                        Amount(Predicate::Capacity, total),
                        Amount(Predicate::Reservation, Some(used)),
                    ) if matches!(question, Question::Difference { capacity, reservation } if *reservation == used
                            && match capacity { Quantity::Known(id) => total == Some(*id), _ => total.is_none() }) =>
                    {
                        Result(*rule)
                    }
                    (
                        Rule::Compare | Rule::CapacityConstraint,
                        Amount(role, Some(a)),
                        Amount(Predicate::Capacity, Some(b)),
                    ) if matches!(question, Question::Compare { left, right, fits } if *left == a && *right == b
                            && role == if *fits { Predicate::Reservation } else { Predicate::Capacity }) =>
                    {
                        Result(*rule)
                    }
                    _ => return Err(bad),
                };
                (meaning, own | dependencies[*left] | dependencies[*right])
            }
        };
        meanings[index] = Some(meaning);
        dependencies[index] = deps;
    }
    let expected = match question {
        Question::All(ids) => Meaning::Set((1 << ids.len()) - 1),
        Question::Traverse { from, to, relation } => Meaning::Edge(*relation, *from, *to),
        Question::Establish(goal) => Meaning::Fact(*goal),
        _ => Meaning::Result(proof.rule),
    };
    if proof.root + 1 != proof.nodes.len()
        || !matches!(proof.nodes[proof.root], Node::Derived { .. })
        || meanings[proof.root] != Some(expected)
        || u32::from(dependencies[proof.root]) != (1 << proof.nodes.len()) - 1
    {
        return Err(bad);
    }
    Ok(())
}

pub(super) fn retain_proof(
    proof: &mut Proof,
    context: &mut ContextManager,
    scope: ContextScope,
    now: u64,
    expire: u64,
    goal: ContextItemId,
) -> Result<Vec<ContextItemId>, Failure> {
    let owner = scope.request_id.ok_or(Failure::InvalidPlan)?;
    let mut ids = Vec::new();
    for node in &proof.nodes {
        let (category, trust, sensitivity, source, revision, mut dependencies, payload) = match node
        {
            Node::Input(Premise::Qualified(claim)) => {
                let first = claim.evidence.first().ok_or(Failure::Verification)?;
                (
                    ContextCategory::EvidenceReference,
                    ContextTrust::Verified,
                    ContextSensitivity::Session,
                    first.source_id,
                    u64::from(first.revision),
                    Vec::new(),
                    format!(
                        "{} · {:?}",
                        claim.claim.id,
                        claim
                            .evidence
                            .iter()
                            .map(|a| (
                                a.document,
                                a.source_id,
                                a.revision,
                                a.memory_id,
                                a.ordinal,
                                &a.chunk_digest
                            ))
                            .collect::<Vec<_>>()
                    ),
                )
            }
            Node::Input(Premise::Remembered { label, record }) => (
                ContextCategory::Premise,
                ContextTrust::UserProvided,
                ContextSensitivity::UserPrivate,
                record.id,
                u64::from(record.revision),
                Vec::new(),
                format!(
                    "{label} · {}{}",
                    crate::logic::format_value(record.value),
                    record.unit.label()
                ),
            ),
            Node::Input(Premise::Assumption { value, unit }) => (
                ContextCategory::Constraint,
                ContextTrust::UserProvided,
                ContextSensitivity::Session,
                0,
                0,
                Vec::new(),
                format!(
                    "Assumed {}{}",
                    crate::logic::format_value(*value),
                    unit.label()
                ),
            ),
            Node::Derived { left, right, rule } => (
                ContextCategory::PendingOperation,
                ContextTrust::Temporary,
                ContextSensitivity::Session,
                0,
                0,
                vec![
                    *ids.get(*left).ok_or(Failure::InvalidPlan)?,
                    *ids.get(*right).ok_or(Failure::InvalidPlan)?,
                ],
                rule.label().into(),
            ),
        };
        if dependencies.is_empty() {
            dependencies.push(goal);
        }
        let id = context
            .insert(ContextInsert {
                category,
                scope,
                source_id: source,
                source_revision: revision,
                created_at_ns: now,
                expires_at_ns: Some(expire),
                relevance: u16::MAX,
                trust,
                sensitivity,
                dependencies,
                payload: payload.into_bytes(),
            })
            .map_err(|_| Failure::Limit)?;
        context.pin(id, owner, scope).map_err(|_| Failure::Limit)?;
        ids.push(id);
    }
    proof.retained_items = ids.len() as u32;
    proof.retained_bytes = ids.iter().try_fold(0, |bytes, id| {
        let item = context
            .get(*id, scope, now)
            .map_err(|_| Failure::Verification)?;
        Ok(bytes + item.logical_bytes())
    })?;
    Ok(ids)
}

#[cfg(test)]
mod tests {
    use super::*;
    use wiseowl_memory::context::ContextBudget;

    #[test]
    fn pinned_proof_survives_pressure_and_releases_dependencies() {
        let scope = ContextScope::request(7, 9);
        let mut context = ContextManager::new(ContextBudget {
            max_items: 5,
            ..ContextBudget::default()
        });
        let item = |category| ContextInsert {
            category,
            scope,
            source_id: 0,
            source_revision: 0,
            created_at_ns: 1,
            expires_at_ns: None,
            relevance: 0,
            trust: ContextTrust::Temporary,
            sensitivity: ContextSensitivity::Session,
            dependencies: Vec::new(),
            payload: vec![1; 16],
        };
        context.begin_request(7).unwrap();
        let goal = context.insert(item(ContextCategory::Goal)).unwrap();
        context.pin(goal, 7, scope).unwrap();
        let mut proof = Proof {
            nodes: vec![
                Node::Input(Premise::Remembered {
                    label: "bench".into(),
                    record: MemoryAmount {
                        id: 21,
                        revision: 3,
                        value: number(7),
                        unit: Unit::GiB,
                    },
                }),
                Node::Input(Premise::Assumption {
                    value: number(2),
                    unit: Unit::GiB,
                }),
                Node::Derived {
                    rule: Rule::Difference,
                    left: 0,
                    right: 1,
                },
            ],
            root: 2,
            rule: Rule::Difference,
            subject: "",
            object: "",
            scope: RAM_SCOPE,
            retained_items: 0,
            retained_bytes: 0,
            search_operations: 0,
            conditional: true,
        };
        let ids = retain_proof(&mut proof, &mut context, scope, 1, 25, goal).unwrap();
        let irrelevant = context.insert(item(ContextCategory::Intermediate)).unwrap();
        context.insert(item(ContextCategory::Intermediate)).unwrap();
        assert!(!context.contains(irrelevant));
        for id in &ids {
            assert!(context.get(*id, scope, 2).unwrap().is_pinned());
        }
        assert_eq!(context.stats().evictions, 1);
        assert!(context
            .get(ids[0], ContextScope::request(7, 19), 2)
            .is_err());
        assert_eq!(context.invalidate_source(21, Some(4)), 1);
        assert!(!context.contains(ids[0]));
        context.cancel_request(7);
        let stats = context.stats();
        assert_eq!(
            (stats.item_count, stats.pin_count, stats.working_bytes),
            (0, 0, 0)
        );
    }

    #[test]
    fn semantic_verifier_rejects_self_support_and_wrong_premise_types() {
        let question = Question::Difference {
            capacity: Quantity::Assumed(number(16), Unit::GiB),
            reservation: "workload",
        };
        let mut proof = Proof {
            nodes: vec![
                Node::Input(Premise::Assumption {
                    value: number(16),
                    unit: Unit::GiB,
                }),
                Node::Input(Premise::Assumption {
                    value: number(3),
                    unit: Unit::GiB,
                }),
                Node::Derived {
                    rule: Rule::Difference,
                    left: 0,
                    right: 2,
                },
            ],
            root: 2,
            rule: Rule::Difference,
            subject: "",
            object: "",
            scope: RAM_SCOPE,
            retained_items: 0,
            retained_bytes: 0,
            search_operations: 0,
            conditional: true,
        };
        assert_eq!(verify_goal(&question, &proof), Err(Failure::Verification));
        proof.nodes[2] = Node::Derived {
            rule: Rule::Difference,
            left: 0,
            right: 1,
        };
        assert_eq!(verify_goal(&question, &proof), Err(Failure::Verification));
    }
}
