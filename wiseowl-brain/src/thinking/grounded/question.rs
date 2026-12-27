//! Controlled English for reviewed evidence goals.

use super::{edge, is_fact, slot};
use crate::synthesis::{ConceptId, Knowledge, Predicate, Proposition};
use crate::thinking::{english, Failure, Unit};
use alloc::string::String;
use wiseowl_index::tokenize::normalize_for_retrieval;
use wiseowl_logic::Value;

#[derive(Debug)]
pub(crate) enum Quantity {
    Known(ConceptId),
    Remembered(String),
    Assumed(Value, Unit),
}

#[derive(Debug)]
pub(crate) enum Question {
    All(heapless::Vec<ConceptId, 4>),
    Traverse {
        from: ConceptId,
        to: ConceptId,
        relation: Predicate,
    },
    Establish(ConceptId),
    Difference {
        capacity: Quantity,
        reservation: ConceptId,
    },
    Compare {
        left: ConceptId,
        right: ConceptId,
        fits: bool,
    },
}

pub(crate) fn understand(input: &str, knowledge: Knowledge) -> Option<Result<Question, Failure>> {
    let explicit = input
        .get(..14)
        .is_some_and(|p| p.eq_ignore_ascii_case("from evidence:"));
    // Short-circuit the inexpensive common routes before normalizing the turn.
    let first = input.split_whitespace().next()?;
    if !explicit
        && !["does", "how", "do", "can"]
            .iter()
            .any(|w| first.eq_ignore_ascii_case(w))
    {
        return None;
    }
    let normalized = normalize_for_retrieval(input);
    let text = normalized.trim_end_matches('.').trim();
    let text = text.strip_prefix("from evidence: ").unwrap_or(text);
    let resolve = |entity: &str| knowledge.resolve_entity(entity.trim());
    if let Some(tail) = text.strip_prefix("does ") {
        for (marker, relation) in [
            (" indirectly start ", Predicate::Starts),
            (" indirectly depend on ", Predicate::DependsOn),
            (" belong indirectly to ", Predicate::PartOf),
        ] {
            if let Some((from, to)) = tail.split_once(marker) {
                return Some((|| {
                    Ok(Question::Traverse {
                        from: resolve(from)?,
                        to: resolve(to)?,
                        relation,
                    })
                })());
            }
        }
        if let Some((left, right)) = tail.split_once(" fit within ") {
            let left = resolve(left);
            let right = resolve(right);
            if explicit
                || !matches!(
                    (&left, &right),
                    (Err(Failure::MissingPremise), Err(Failure::MissingPremise))
                )
            {
                return Some((|| {
                    Ok(Question::Compare {
                        left: left?,
                        right: right?,
                        fits: true,
                    })
                })());
            }
        }
        if let Some((left, right)) = tail.split_once(" have at least as much ram as ") {
            return Some((|| {
                Ok(Question::Compare {
                    left: resolve(left)?,
                    right: resolve(right)?,
                    fits: false,
                })
            })());
        }
    }
    if let Some(tail) = text
        .strip_prefix("how much ram remains after reserving ")
        .or_else(|| text.strip_prefix("how much ram is left after reserving "))
    {
        return Some((|| {
            let (reservation, capacity) =
                tail.split_once(" from ").ok_or(Failure::MissingPremise)?;
            let capacity = if let Some(label) = capacity
                .strip_prefix("remembered ")
                .and_then(|s| s.strip_suffix(" ram"))
            {
                if label.is_empty() || label.len() > 48 {
                    return Err(Failure::Ambiguous);
                }
                Quantity::Remembered(label.into())
            } else if let Some(amount) = capacity.strip_prefix("a hypothetical ") {
                let (value, unit) = english::memory(amount)?;
                Quantity::Assumed(value, unit)
            } else {
                Quantity::Known(resolve(capacity)?)
            };
            Ok(Question::Difference {
                capacity,
                reservation: resolve(reservation)?,
            })
        })());
    }
    if let Some(tail) = text.strip_prefix("can the evidence establish ") {
        return Some(resolve(tail).map(Question::Establish));
    }
    if let Some(tail) = text.strip_prefix("do all of these hold: ") {
        return Some((|| {
            let mut ids = heapless::Vec::new();
            for entity in tail.split(" and ") {
                let id = resolve(entity)?;
                if ids.contains(&id) {
                    return Err(Failure::Ambiguous);
                }
                ids.push(id).map_err(|_| Failure::Limit)?;
            }
            if ids.len() < 2 {
                return Err(Failure::MissingPremise);
            }
            Ok(Question::All(ids))
        })());
    }
    explicit.then_some(Err(Failure::Unsupported))
}

impl Question {
    pub(super) fn initial(&self, p: &Proposition) -> bool {
        match self {
            Self::All(ids) => p.predicate == Predicate::Holds && ids.contains(&p.subject),
            Self::Traverse { from, relation, .. } => {
                edge(p, *relation).is_some_and(|(a, _)| a == *from)
            }
            Self::Establish(goal) => {
                is_fact(p, *goal) || edge(p, Predicate::Implies).is_some_and(|(_, to)| to == *goal)
            }
            Self::Difference {
                capacity,
                reservation,
            } => {
                slot(p, *reservation, Predicate::Reservation)
                    || matches!(capacity, Quantity::Known(id) if slot(p, *id, Predicate::Capacity))
            }
            Self::Compare { left, right, fits } => {
                slot(
                    p,
                    *left,
                    if *fits {
                        Predicate::Reservation
                    } else {
                        Predicate::Capacity
                    },
                ) || slot(p, *right, Predicate::Capacity)
            }
        }
    }

    pub(super) fn extend(&self, p: &Proposition, known: &Proposition) -> bool {
        match self {
            Self::Traverse { relation, .. } => edge(known, *relation)
                .zip(edge(p, *relation))
                .is_some_and(|((_, to), (from, _))| from == to),
            Self::Establish(_) => edge(known, Predicate::Implies).is_some_and(|(from, _)| {
                is_fact(p, from) || edge(p, Predicate::Implies).is_some_and(|(_, to)| to == from)
            }),
            _ => false,
        }
    }
}
