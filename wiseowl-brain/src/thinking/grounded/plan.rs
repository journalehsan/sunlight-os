//! Bounded search and lowering into the existing typed Thinking plan.

use super::{
    edge, is_fact, slot, usable, MemoryAmount, Node, Premise, Proof, Quantity, Question, Rule,
    MAX_CLAIMS, MAX_HOPS, MAX_SEARCH_OPERATIONS, RAM_SCOPE,
};
use crate::synthesis::{
    ConceptId, Facet, Knowledge, Object, Polarity, Predicate, Proposition, SupportedClaim,
};
use crate::thinking::{number, Constraint, Failure, Goal, Problem, Relation, Unit};
use alloc::vec::Vec;
use wiseowl_logic::{BinaryOp as Op, Value};

pub(super) struct Search<'a> {
    pub(super) active: &'a [SupportedClaim],
    pub(super) operations: u16,
    pub(super) conflict: Option<(usize, usize)>,
    pub(super) checkpoint: &'a dyn Fn() -> Result<(), Failure>,
}

impl Search<'_> {
    fn visit(&mut self) -> Result<(), Failure> {
        self.operations += 1;
        if self.operations > MAX_SEARCH_OPERATIONS {
            return Err(Failure::Limit);
        }
        (self.checkpoint)()
    }

    fn choose(
        &mut self,
        matches: impl Fn(&Proposition) -> bool,
        scope: Option<&str>,
    ) -> Result<usize, Failure> {
        let mut selected = None;
        let mut incompatible = false;
        let mut negatives = heapless::Vec::<usize, MAX_CLAIMS>::new();
        for (i, c) in self.active.iter().enumerate() {
            self.visit()?;
            let p = &c.claim.proposition;
            if !matches(p) {
                continue;
            }
            if !usable(p) || scope.is_some_and(|s| p.scope != Some(s)) {
                incompatible = true;
                continue;
            }
            if p.polarity == Polarity::Negative {
                negatives.push(i).map_err(|_| Failure::Limit)?;
                continue;
            }
            if let Some(previous) = selected {
                let first: &SupportedClaim = &self.active[previous];
                if first.claim.proposition.scope != p.scope {
                    return Err(Failure::Scope);
                }
                if first.claim.proposition != *p {
                    self.conflict = Some((previous, i));
                    return Err(Failure::Conflict);
                }
            } else {
                selected = Some(i);
            }
        }
        let negative = selected.and_then(|index| {
            let scope = self.active[index].claim.proposition.scope;
            negatives
                .into_iter()
                .find(|&i| self.active[i].claim.proposition.scope == scope)
        });
        match (selected, negative, incompatible) {
            (Some(index), Some(against), _) => {
                self.conflict = Some((index, against));
                Err(Failure::Conflict)
            }
            (Some(index), None, _) => Ok(index),
            (None, _, true) => Err(Failure::Scope),
            _ => Err(Failure::MissingPremise),
        }
    }

    // Simple paths only. The same entity cannot establish its own ancestry
    // or its own implication premise.
    fn path(
        &mut self,
        from: ConceptId,
        to: ConceptId,
        relation: Predicate,
        scope: Option<&str>,
        path: &mut heapless::Vec<usize, MAX_HOPS>,
        seen: &mut heapless::Vec<ConceptId, { MAX_HOPS + 1 }>,
    ) -> Result<bool, Failure> {
        let mut incompatible = false;
        for i in 0..self.active.len() {
            self.visit()?;
            let p = &self.active[i].claim.proposition;
            let Some((start, next)) = edge(p, relation) else {
                continue;
            };
            if start != from || seen.contains(&next) || p.polarity != Polarity::Positive {
                continue;
            }
            // Ask for indirect ancestry; a direct edge is not a two-edge proof.
            if path.is_empty() && next == to {
                continue;
            }
            let checked = match self.choose(|q| edge(q, relation) == Some((start, next)), scope) {
                Ok(index) => index,
                Err(Failure::Scope) => {
                    incompatible = true;
                    continue;
                }
                Err(error) => return Err(error),
            };
            let p = &self.active[checked].claim.proposition;
            path.push(checked).map_err(|_| Failure::Limit)?;
            seen.push(next).map_err(|_| Failure::Limit)?;
            if next == to {
                return Ok(true);
            }
            match self.path(next, to, relation, p.scope, path, seen) {
                Ok(true) => return Ok(true),
                Ok(false) => {}
                Err(Failure::Scope) => incompatible = true,
                Err(error) => return Err(error),
            }
            seen.pop();
            path.pop();
        }
        if incompatible {
            Err(Failure::Scope)
        } else {
            Ok(false)
        }
    }

    fn implication(
        &mut self,
        to: ConceptId,
        scope: Option<&str>,
        links: &mut heapless::Vec<usize, MAX_HOPS>,
        seen: &mut heapless::Vec<ConceptId, { MAX_HOPS + 1 }>,
    ) -> Result<Option<usize>, Failure> {
        let direct = self.choose(|p| is_fact(p, to), scope);
        // A direct assertion of the goal isn't evidence of a derivation.
        if !links.is_empty() {
            match direct {
                Ok(found) => return Ok(Some(found)),
                Err(Failure::MissingPremise) => {}
                Err(error) => return Err(error),
            }
        } else if matches!(direct, Err(Failure::Conflict | Failure::Scope)) {
            return direct.map(Some);
        }
        for i in 0..self.active.len() {
            self.visit()?;
            let p = &self.active[i].claim.proposition;
            let Some((from, end)) = edge(p, Predicate::Implies) else {
                continue;
            };
            if end != to || seen.contains(&from) || p.polarity != Polarity::Positive {
                continue;
            }
            let checked =
                self.choose(|q| edge(q, Predicate::Implies) == Some((from, end)), scope)?;
            let p = &self.active[checked].claim.proposition;
            links.push(checked).map_err(|_| Failure::Limit)?;
            seen.push(from).map_err(|_| Failure::Limit)?;
            if let Some(base) = self.implication(from, p.scope, links, seen)? {
                if let Some(against) = self.active.iter().position(|claim| {
                    let q = &claim.claim.proposition;
                    is_fact(q, to)
                        && usable(q)
                        && q.scope == p.scope
                        && q.polarity == Polarity::Negative
                }) {
                    self.conflict = Some((base, against));
                    return Err(Failure::Conflict);
                }
                return Ok(Some(base));
            }
            seen.pop();
            links.pop();
        }
        Ok(None)
    }
}

fn quantity(p: &Proposition) -> Result<(Value, Unit), Failure> {
    if p.facet != Facet::Measurement || p.scope != Some(RAM_SCOPE) {
        return Err(Failure::Scope);
    }
    let Object::Quantity { value, unit } = p.object else {
        return Err(Failure::Units);
    };
    let unit = match unit {
        "MiB" => Unit::MiB,
        "GiB" => Unit::GiB,
        _ => return Err(Failure::Units),
    };
    Ok((number(i128::from(value)), unit))
}

struct Bindings {
    problem: Problem,
    nodes: Vec<Node>,
}

impl Bindings {
    fn input(&mut self, premise: Premise, value: Value, unit: Unit) -> Result<usize, Failure> {
        let node = self
            .problem
            .fact("Evidence", value, unit, self.nodes.len() as u8)?;
        self.nodes.push(Node::Input(premise));
        Ok(node)
    }

    fn qualified(&mut self, active: &[SupportedClaim], index: usize) -> Result<usize, Failure> {
        let claim = &active[index];
        let (value, unit) = match claim.claim.proposition.predicate {
            Predicate::Capacity | Predicate::Reservation => quantity(&claim.claim.proposition)?,
            _ => (Value::Boolean(true), Unit::Truth),
        };
        self.input(
            Premise::Qualified(SupportedClaim {
                claim: claim.claim,
                evidence: claim.evidence.clone(),
            }),
            value,
            unit,
        )
    }

    fn derive(&mut self, left: usize, right: usize, rule: Rule) -> Result<usize, Failure> {
        let relation = match rule {
            Rule::Difference => Relation::CapacityDifference(left, right),
            Rule::Compare => Relation::Compare(left, right, Op::GreaterEqual),
            Rule::CapacityConstraint => Relation::Compare(left, right, Op::LessEqual),
            Rule::ModusPonens => Relation::ModusPonens(left, right),
            _ => Relation::And(left, right),
        };
        let node = self.problem.push(relation)?;
        self.nodes.push(Node::Derived { rule, left, right });
        Ok(node)
    }
}

pub(super) fn lower_question(
    search: &mut Search<'_>,
    question: &Question,
    knowledge: Knowledge,
    remembered: &Option<MemoryAmount>,
) -> Result<(Problem, Proof), Failure> {
    let goal = match question {
        Question::Difference { .. } => Goal::BudgetDifference,
        Question::Compare { .. } => Goal::Comparison,
        _ => Goal::Conclusion,
    };
    let mut plan = Bindings {
        problem: Problem::new(goal),
        nodes: Vec::new(),
    };
    let (root, rule, subject, object, scope, conditional) = match question {
        Question::All(ids) => {
            let mut root = None;
            let mut scope = None;
            for &id in ids {
                let i = search.choose(|p| is_fact(p, id), scope)?;
                scope = search.active[i].claim.proposition.scope;
                let input = plan.qualified(search.active, i)?;
                root = Some(match root {
                    Some(previous) => plan.derive(previous, input, Rule::Conjunction)?,
                    None => input,
                });
            }
            (
                root.ok_or(Failure::InvalidPlan)?,
                Rule::Conjunction,
                "",
                "",
                scope,
                false,
            )
        }
        Question::Traverse { from, to, relation } => {
            let rule = match relation {
                Predicate::Starts => Rule::StartupAncestry,
                Predicate::DependsOn => Rule::ScopedDependency,
                Predicate::PartOf => Rule::ComponentMembership,
                _ => return Err(Failure::Unsupported),
            };
            let mut path = heapless::Vec::new();
            let mut seen = heapless::Vec::new();
            seen.push(*from).map_err(|_| Failure::Limit)?;
            if from == to || !search.path(from, to, *relation, None, &mut path, &mut seen)? {
                return Err(Failure::UnknownConclusion);
            }
            let scope = search.active[path[0]].claim.proposition.scope;
            let mut root = plan.qualified(search.active, path[0])?;
            for &i in &path[1..] {
                let next = plan.qualified(search.active, i)?;
                root = plan.derive(root, next, rule)?;
            }
            (
                root,
                rule,
                knowledge.surface(from),
                knowledge.surface(to),
                scope,
                false,
            )
        }
        Question::Establish(to) => {
            let mut links = heapless::Vec::new();
            let mut seen = heapless::Vec::new();
            seen.push(*to).map_err(|_| Failure::Limit)?;
            let base = search
                .implication(to, None, &mut links, &mut seen)?
                .ok_or(Failure::UnknownConclusion)?;
            let scope = search.active[base].claim.proposition.scope;
            let mut root = plan.qualified(search.active, base)?;
            for &i in links.iter().rev() {
                let next = plan.qualified(search.active, i)?;
                root = plan.derive(root, next, Rule::ModusPonens)?;
            }
            (
                root,
                Rule::ModusPonens,
                knowledge.surface(to),
                "",
                scope,
                false,
            )
        }
        Question::Difference {
            capacity,
            reservation,
        } => {
            let consumed = search.choose(
                |p| slot(p, reservation, Predicate::Reservation),
                Some(RAM_SCOPE),
            )?;
            let total = match capacity {
                Quantity::Known(id) => {
                    let i = search.choose(|p| slot(p, id, Predicate::Capacity), Some(RAM_SCOPE))?;
                    plan.qualified(search.active, i)?
                }
                Quantity::Remembered(label) => {
                    let record = remembered.clone().ok_or(Failure::MissingPremise)?;
                    let (value, unit) = (record.value, record.unit);
                    plan.input(
                        Premise::Remembered {
                            label: label.clone(),
                            record,
                        },
                        value,
                        unit,
                    )?
                }
                Quantity::Assumed(value, unit) => plan.input(
                    Premise::Assumption {
                        value: *value,
                        unit: *unit,
                    },
                    *value,
                    *unit,
                )?,
            };
            let consumed = plan.qualified(search.active, consumed)?;
            for input in [total, consumed] {
                plan.problem
                    .constraints
                    .push(Constraint::AtLeast(input, 0))
                    .map_err(|_| Failure::Limit)?;
            }
            let root = plan.derive(total, consumed, Rule::Difference)?;
            (
                root,
                Rule::Difference,
                "",
                knowledge.surface(reservation),
                Some(RAM_SCOPE),
                !matches!(capacity, Quantity::Known(_)),
            )
        }
        Question::Compare { left, right, fits } => {
            let rule = if *fits {
                Rule::CapacityConstraint
            } else {
                Rule::Compare
            };
            let a = search.choose(
                |p| {
                    slot(
                        p,
                        left,
                        if *fits {
                            Predicate::Reservation
                        } else {
                            Predicate::Capacity
                        },
                    )
                },
                Some(RAM_SCOPE),
            )?;
            let b = search.choose(|p| slot(p, right, Predicate::Capacity), Some(RAM_SCOPE))?;
            let a = plan.qualified(search.active, a)?;
            let b = plan.qualified(search.active, b)?;
            (
                plan.derive(a, b, rule)?,
                rule,
                knowledge.surface(left),
                knowledge.surface(right),
                Some(RAM_SCOPE),
                false,
            )
        }
    };
    plan.problem.goal_node = root;
    Ok((
        plan.problem,
        Proof {
            nodes: plan.nodes,
            root,
            rule,
            subject,
            object,
            scope: scope.ok_or(Failure::Scope)?,
            retained_items: 0,
            retained_bytes: 0,
            search_operations: search.operations,
            conditional,
        },
    ))
}
