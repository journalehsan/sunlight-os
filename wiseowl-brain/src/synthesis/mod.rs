//! Reviewed knowledge, bounded planning and controlled English realization.
use alloc::{string::String, vec, vec::Vec};

use wiseowl_index::qualified_evidence::{
    EvidenceLocator, QualifiedChunk, MAX_EVIDENCE_BYTES, MAX_EVIDENCE_CHUNKS,
};

use crate::chat::KnowledgeRetriever;

mod digests;
mod knowledge;
mod question;
mod realize;
pub(crate) use realize::{render_grounded_thinking, render_thinking};

pub type ConceptId = &'static str;
pub type ClaimId = &'static str;
pub const MAX_CANDIDATES: usize = 64;
pub const MAX_OUTPUT_BYTES: usize = 4096;
const MAX_SUMMARY_POINTS: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Intent {
    Definition,
    Purpose,
    Property,
    Relationship,
    Comparison,
    Advantage,
    Limitation,
    Summary,
}

pub struct Concept {
    pub id: ConceptId,
    surface: &'static str,
    plural: bool,
    aliases: &'static [&'static str],
    comparison_aliases: &'static [&'static str],
    reasoning_only: bool,
}

impl Concept {
    pub const fn new(
        id: ConceptId,
        surface: &'static str,
        aliases: &'static [&'static str],
    ) -> Self {
        Self {
            id,
            surface,
            aliases,
            comparison_aliases: &[],
            reasoning_only: false,
            plural: false,
        }
    }

    pub const fn reasoning_only(mut self) -> Self {
        self.reasoning_only = true;
        self
    }

    pub const fn comparison_aliases(mut self, aliases: &'static [&'static str]) -> Self {
        self.comparison_aliases = aliases;
        self
    }

    pub const fn plural(mut self) -> Self {
        self.plural = true;
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Predicate {
    Definition,
    Provides,
    Permits,
    Property,
    Constrains,
    Protects,
    Establishes,
    Prevents,
    PartOf,
    Contains,
    Measures,
    Starts,
    DependsOn,
    Implies,
    Holds,
    Capacity,
    Reservation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Facet {
    Role,
    Access,
    Validity,
    Safety,
    Deadlock,
    Protocol,
    Input,
    Resources,
    Membership,
    Measurement,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Modality {
    Asserted,
    Can,
    Usually,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Polarity {
    Positive,
    Negative,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Object {
    Concept(ConceptId),
    Phrase(&'static str),
    Quantity { value: u32, unit: &'static str },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Proposition {
    pub subject: ConceptId,
    pub predicate: Predicate,
    pub facet: Facet,
    pub object: Object,
    pub polarity: Polarity,
    pub modality: Modality,
    pub condition: Option<&'static str>,
    pub version: Option<u16>,
    pub related: Option<ConceptId>,
    pub scope: Option<&'static str>,
}

impl Proposition {
    pub const fn new(
        subject: ConceptId,
        predicate: Predicate,
        facet: Facet,
        object: Object,
    ) -> Self {
        Self {
            subject,
            predicate,
            facet,
            object,
            polarity: Polarity::Positive,
            modality: Modality::Asserted,
            condition: None,
            version: None,
            related: None,
            scope: None,
        }
    }

    pub const fn qualified(
        mut self,
        modality: Modality,
        polarity: Polarity,
        condition: Option<&'static str>,
    ) -> Self {
        self.modality = modality;
        self.polarity = polarity;
        self.condition = condition;
        self
    }

    pub const fn scoped(mut self, scope: &'static str) -> Self {
        self.scope = Some(scope);
        self
    }

    pub const fn related(mut self, related: ConceptId) -> Self {
        self.related = Some(related);
        self
    }

    pub const fn version(mut self, version: u16) -> Self {
        self.version = Some(version);
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Claim {
    pub id: ClaimId,
    pub proposition: Proposition,
}

impl Claim {
    pub const fn new(id: ClaimId, proposition: Proposition) -> Self {
        Self { id, proposition }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Assertion {
    id: &'static str,
    claim: ClaimId,
    document: &'static str,
    source_digest: &'static str,
    heading: &'static str,
    quote: &'static str,
}

impl Assertion {
    /// Explicit reviewed annotation. Production annotations are versioned with the source tree.
    pub const fn reviewed(
        id: &'static str,
        claim: ClaimId,
        document: &'static str,
        source_digest: &'static str,
        heading: &'static str,
        quote: &'static str,
    ) -> Self {
        Self {
            id,
            claim,
            document,
            source_digest,
            heading,
            quote,
        }
    }

    fn locator(&self) -> EvidenceLocator {
        EvidenceLocator {
            document_id: self.document.into(),
            source_digest: self.source_digest.into(),
            heading: self.heading.into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attachment {
    pub assertion: &'static str,
    pub document: &'static str,
    pub source_digest: &'static str,
    pub heading: &'static str,
    pub source_path: String,
    pub source_id: u64,
    pub revision: u32,
    pub memory_id: u64,
    pub ordinal: u32,
    pub chunk_digest: String,
    pub byte_start: usize,
    pub byte_end: usize,
    pub quote: &'static str,
}

#[derive(Debug, PartialEq, Eq)]
pub struct SupportedClaim {
    pub claim: Claim,
    pub evidence: Vec<Attachment>,
}

#[derive(Debug)]
pub enum Unit {
    Clause(SupportedClaim),
    AlignedContrast {
        first: SupportedClaim,
        second: SupportedClaim,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Disposition {
    Answer,
    Conflict,
    Clarification,
    Insufficient,
    Unrecognized,
    Unavailable,
}

#[derive(Debug)]
pub struct ResponsePlan {
    pub intent: Option<Intent>,
    pub focus: Vec<ConceptId>,
    pub disposition: Disposition,
    pub units: Vec<Unit>,
    pub missing: Vec<ClaimId>,
    pub output_budget: usize,
}

#[derive(Debug, Default)]
pub struct StageTimes {
    pub understanding_us: u64,
    pub retrieval_us: u64,
    pub selection_us: u64,
    pub planning_us: u64,
    pub realization_us: u64,
    pub verification_us: u64,
}

#[derive(Debug)]
pub struct Trace {
    pub plan: ResponsePlan,
    pub text: String,
    pub times: StageTimes,
    pub verification_failed: bool,
    pub unsupported_request: bool,
}

#[derive(Clone, Copy)]
pub struct Knowledge {
    pub concepts: &'static [Concept],
    pub claims: &'static [Claim],
    pub assertions: &'static [Assertion],
}

pub const REVIEWED_V1: Knowledge = Knowledge {
    concepts: knowledge::CONCEPTS,
    claims: knowledge::CLAIMS,
    assertions: knowledge::ASSERTIONS,
};

impl Knowledge {
    pub(crate) fn resolve_entity(self, alias: &str) -> Result<ConceptId, crate::thinking::Failure> {
        use crate::thinking::Failure;
        let mut matches = self
            .concepts
            .iter()
            .filter(|concept| concept.id == alias || concept.aliases.contains(&alias));
        let first = matches.next().ok_or(Failure::MissingPremise)?;
        if matches.any(|concept| concept.id != first.id) {
            return Err(Failure::Ambiguous);
        }
        Ok(first.id)
    }

    pub(crate) fn surface(self, id: ConceptId) -> &'static str {
        self.concepts
            .iter()
            .find(|c| c.id == id)
            .map_or(id, |c| c.surface)
    }

    pub fn synthesize(
        self,
        retriever: &mut impl KnowledgeRetriever,
        input: &str,
        prior: &[ConceptId],
        clock_us: impl Fn() -> u64,
    ) -> Trace {
        use question::Understanding;
        let requested = input.trim().trim_end_matches(['?', '.']);
        let lower = requested.to_ascii_lowercase();
        let (input, style) = if let Some(topic) = lower
            .strip_suffix(" in a table")
            .filter(|topic| topic.starts_with("compare ") || topic.starts_with("contrast "))
        {
            (&requested[..topic.len()], realize::Style::ComparisonTable)
        } else if lower.starts_with("contrast ") {
            (input, realize::Style::SeparateContrast)
        } else {
            (input, realize::Style::Stable)
        };
        let start = clock_us();
        let understanding = question::understand(input, prior, self.concepts);
        let mut times = StageTimes {
            understanding_us: clock_us() - start,
            ..StageTimes::default()
        };
        let mut plan = ResponsePlan {
            intent: None,
            focus: Vec::new(),
            disposition: Disposition::Unrecognized,
            units: Vec::new(),
            missing: Vec::new(),
            output_budget: MAX_OUTPUT_BYTES,
        };

        let unsupported_request = matches!(understanding, Understanding::Unsupported);
        match understanding {
            Understanding::Ambiguous => plan.disposition = Disposition::Clarification,
            Understanding::Unsupported => plan.disposition = Disposition::Insufficient,
            Understanding::Unrecognized => {}
            Understanding::Question(question) => {
                let started = clock_us();
                plan.intent = Some(question.intent);
                plan.focus = question.focus;
                let candidates = self
                    .claims
                    .iter()
                    .filter(|claim| {
                        relevant(
                            &claim.proposition,
                            question.intent,
                            &plan.focus,
                            question.version,
                        )
                    })
                    .take(MAX_CANDIDATES + 1)
                    .collect::<Vec<_>>();
                let request = CandidateEvidence::new(self.assertions, &candidates);
                times.selection_us = clock_us() - started;
                plan.disposition = Disposition::Insufficient;
                if let Some(request) = request {
                    let started = clock_us();
                    let chunks = retriever.qualified_evidence(&request.locators);
                    times.retrieval_us = clock_us() - started;
                    match chunks {
                        Ok(chunks) => {
                            let started = clock_us();
                            let active =
                                request.select(&candidates, &chunks, &mut plan.missing, true);
                            times.selection_us += clock_us() - started;
                            let started = clock_us();
                            plan_content(&mut plan, active, question.intent);
                            times.planning_us = clock_us() - started;
                        }
                        Err(_) => plan.disposition = Disposition::Unavailable,
                    }
                }
            }
        }

        let started = clock_us();
        let mut text = realize::render(&plan, self.concepts, style);
        times.realization_us = clock_us() - started;

        let mut verification_failed = false;
        // Verify all relevant locators again, including missing/conflicting candidates.
        // A newly available opposing assertion must prevent publication of the old plan.
        if matches!(
            plan.disposition,
            Disposition::Answer | Disposition::Conflict
        ) {
            let started = clock_us();
            let candidates = self
                .claims
                .iter()
                .filter(|claim| {
                    relevant(
                        &claim.proposition,
                        plan.intent.unwrap(),
                        &plan.focus,
                        plan_version(&plan),
                    )
                })
                .take(MAX_CANDIDATES + 1)
                .collect::<Vec<_>>();
            let verified = CandidateEvidence::new(self.assertions, &candidates)
                .and_then(|request| {
                    let chunks = retriever.qualified_evidence(&request.locators).ok()?;
                    let mut missing = Vec::new();
                    let mut check = ResponsePlan {
                        intent: plan.intent,
                        focus: plan.focus.clone(),
                        disposition: Disposition::Insufficient,
                        units: Vec::new(),
                        missing: Vec::new(),
                        output_budget: plan.output_budget,
                    };
                    let active = request.select(&candidates, &chunks, &mut missing, true);
                    plan_content(&mut check, active, plan.intent.unwrap());
                    Some(missing == plan.missing && check.same_content(&plan))
                })
                .unwrap_or(false);
            if !verified || text.is_none() {
                verification_failed = true;
                plan.units.clear();
                plan.disposition = if verified {
                    Disposition::Insufficient
                } else {
                    Disposition::Unavailable
                };
                text = realize::render(&plan, self.concepts, style);
            }
            times.verification_us = clock_us() - started;
        }
        Trace {
            plan,
            text: text.unwrap_or_default(),
            times,
            verification_failed,
            unsupported_request,
        }
    }
}

fn plan_version(plan: &ResponsePlan) -> Option<u16> {
    plan.claims()
        .next()
        .and_then(|claim| claim.claim.proposition.version)
}

impl ResponsePlan {
    pub fn claims(&self) -> impl Iterator<Item = &SupportedClaim> {
        self.units.iter().flat_map(|unit| {
            match unit {
                Unit::Clause(claim) => [Some(claim), None],
                Unit::AlignedContrast { first, second } => [Some(first), Some(second)],
            }
            .into_iter()
            .flatten()
        })
    }

    fn same_content(&self, other: &Self) -> bool {
        self.disposition == other.disposition
            && self
                .claims()
                .map(|c| (c.claim.id, &c.evidence))
                .eq(other.claims().map(|c| (c.claim.id, &c.evidence)))
    }
}

fn relevant(p: &Proposition, intent: Intent, focus: &[ConceptId], version: Option<u16>) -> bool {
    if p.scope.is_some() || !focus.contains(&p.subject) || p.version != version {
        return false;
    }
    use Predicate::*;
    match intent {
        Intent::Definition => p.predicate == Definition,
        Intent::Summary if focus.len() == 1 => true,
        Intent::Summary => p.predicate == Definition,
        Intent::Purpose => matches!(p.predicate, Provides | Permits),
        Intent::Property => matches!(p.predicate, Property | Contains | Measures),
        Intent::Relationship => match p.object {
            Object::Concept(id) => focus.contains(&id),
            _ => p.related.is_some_and(|id| focus.contains(&id)),
        },
        Intent::Comparison => matches!(p.predicate, Definition | Property | Contains),
        Intent::Advantage => matches!(p.predicate, Protects | Permits),
        Intent::Limitation => {
            p.polarity == Polarity::Negative || matches!(p.predicate, Establishes | Prevents)
        }
    }
}

pub(crate) struct CandidateEvidence<'a> {
    pub(crate) locators: Vec<EvidenceLocator>,
    assertions: Vec<(&'a Assertion, usize)>,
}

impl<'a> CandidateEvidence<'a> {
    pub(crate) fn new(assertions: &'a [Assertion], candidates: &[&Claim]) -> Option<Self> {
        if candidates.is_empty() || candidates.len() > MAX_CANDIDATES {
            return None;
        }
        let mut selected = Self {
            locators: Vec::new(),
            assertions: Vec::new(),
        };
        for assertion in assertions
            .iter()
            .filter(|a| candidates.iter().any(|c| c.id == a.claim))
        {
            if selected.assertions.len() == MAX_CANDIDATES {
                return None;
            }
            let key = assertion.locator();
            let index = if let Some(index) = selected.locators.iter().position(|k| k == &key) {
                index
            } else {
                if selected.locators.len() == MAX_EVIDENCE_CHUNKS {
                    return None;
                }
                selected.locators.push(key);
                selected.locators.len() - 1
            };
            selected.assertions.push((assertion, index));
        }
        Some(selected)
    }

    pub(crate) fn select(
        &self,
        candidates: &[&Claim],
        chunks: &[QualifiedChunk],
        missing: &mut Vec<ClaimId>,
        merge_equivalent: bool,
    ) -> Vec<SupportedClaim> {
        let mut active: Vec<SupportedClaim> = Vec::new();
        if chunks.len() > MAX_EVIDENCE_CHUNKS
            || chunks.iter().map(|c| c.text.len()).sum::<usize>() > MAX_EVIDENCE_BYTES
        {
            return active;
        }
        for &claim in candidates {
            let mut evidence = Vec::new();
            for &(a, index) in self.assertions.iter().filter(|(a, _)| a.claim == claim.id) {
                if let Some(attachment) = attach(a, index, chunks) {
                    if !evidence.contains(&attachment) {
                        evidence.push(attachment);
                    }
                }
            }
            if evidence.is_empty() {
                missing.push(claim.id);
            } else if let Some(same) = active
                .iter_mut()
                .find(|c| merge_equivalent && c.claim.proposition == claim.proposition)
            {
                same.evidence.extend(
                    evidence
                        .into_iter()
                        .filter(|a| !same.evidence.iter().any(|b| b.assertion == a.assertion))
                        .collect::<Vec<_>>(),
                );
            } else {
                active.push(SupportedClaim {
                    claim: *claim,
                    evidence,
                });
            }
        }
        active
    }
}

fn attach(a: &Assertion, locator: usize, chunks: &[QualifiedChunk]) -> Option<Attachment> {
    if a.quote.is_empty() {
        return None;
    }
    let mut matches = chunks
        .iter()
        .filter(|c| usize::from(c.locator) == locator)
        .flat_map(|c| {
            c.text
                .match_indices(a.quote)
                .map(move |(start, _)| (c, start))
        });
    let (chunk, byte_start) = matches.next()?;
    if matches.next().is_some() {
        return None;
    }
    Some(Attachment {
        assertion: a.id,
        document: a.document,
        source_digest: a.source_digest,
        heading: a.heading,
        source_path: chunk.source_path.clone(),
        source_id: chunk.source_id,
        revision: chunk.source_revision,
        memory_id: chunk.memory_id,
        ordinal: chunk.ordinal,
        chunk_digest: chunk.chunk_digest.clone(),
        byte_start,
        byte_end: byte_start + a.quote.len(),
        quote: a.quote,
    })
}

fn plan_content(plan: &mut ResponsePlan, mut active: Vec<SupportedClaim>, intent: Intent) {
    if let Some((i, j)) = active.iter().enumerate().find_map(|(i, a)| {
        active
            .iter()
            .enumerate()
            .skip(i + 1)
            .find(|(_, b)| contradicts(&a.claim.proposition, &b.claim.proposition))
            .map(|(j, _)| (i, j))
    }) {
        let right = active.remove(j);
        let left = active.remove(i);
        plan.units = vec![Unit::Clause(left), Unit::Clause(right)];
        plan.disposition = Disposition::Conflict;
        return;
    }
    match intent {
        Intent::Comparison => {
            let [first, second] = plan.focus[..] else {
                return;
            };
            let pair = active
                .iter()
                .enumerate()
                .filter(|(_, c)| c.claim.proposition.subject == first)
                .find_map(|(i, a)| {
                    active
                        .iter()
                        .enumerate()
                        .find(|(_, b)| {
                            let (p, q) = (&a.claim.proposition, &b.claim.proposition);
                            q.subject == second
                                && p.facet == q.facet
                                && p.predicate == q.predicate
                                && p.version == q.version
                                && p.object != q.object
                        })
                        .map(|(j, _)| (i, j))
                });
            if let Some((i, j)) = pair {
                let second = active.remove(j);
                let first = active.remove(i - usize::from(j < i));
                plan.units.push(Unit::AlignedContrast { first, second });
            }
        }
        Intent::Summary if plan.focus.len() == 1 => {
            active.sort_by_key(|claim| claim.claim.proposition.predicate != Predicate::Definition);
            let mut facets = Vec::new();
            for claim in active {
                let facet = claim.claim.proposition.facet;
                if !facets.contains(&facet) {
                    facets.push(facet);
                    plan.units.push(Unit::Clause(claim));
                    if facets.len() == MAX_SUMMARY_POINTS {
                        break;
                    }
                }
            }
        }
        Intent::Summary => {
            for id in &plan.focus {
                let Some(i) = active
                    .iter()
                    .position(|c| c.claim.proposition.subject == *id)
                else {
                    plan.units.clear();
                    return;
                };
                plan.units.push(Unit::Clause(active.remove(i)));
            }
        }
        Intent::Definition => plan
            .units
            .extend(active.into_iter().take(1).map(Unit::Clause)),
        Intent::Advantage => plan.units.extend(
            active
                .into_iter()
                .filter(|claim| claim.claim.proposition.polarity == Polarity::Positive)
                .take(MAX_SUMMARY_POINTS)
                .map(Unit::Clause),
        ),
        _ => plan.units.extend(
            active
                .into_iter()
                .take(MAX_SUMMARY_POINTS)
                .map(Unit::Clause),
        ),
    }
    if !plan.units.is_empty() {
        plan.disposition = Disposition::Answer;
    }
}

fn contradicts(a: &Proposition, b: &Proposition) -> bool {
    if a.subject != b.subject
        || a.predicate != b.predicate
        || a.facet != b.facet
        || a.condition != b.condition
        || a.version != b.version
        || a.modality != Modality::Asserted
        || b.modality != Modality::Asserted
    {
        return false;
    }
    (a.object == b.object && a.polarity != b.polarity)
        || (a.predicate == Predicate::Measures
            && a.polarity == Polarity::Positive
            && b.polarity == Polarity::Positive
            && matches!((a.object, b.object),
                (Object::Quantity { value: v1, unit: u1 }, Object::Quantity { value: v2, unit: u2 })
                    if u1 == u2 && v1 != v2))
}
