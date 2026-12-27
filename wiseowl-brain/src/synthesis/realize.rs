use alloc::{format, string::String, vec::Vec};
use core::fmt::Write;

use super::{
    Concept, Disposition, Modality, Object, Polarity, Predicate, Proposition, ResponsePlan,
    SupportedClaim, Unit,
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Style {
    Stable,
    SeparateContrast,
    ComparisonTable,
}

pub(super) fn render(plan: &ResponsePlan, concepts: &[Concept], style: Style) -> Option<String> {
    let mut text = String::new();
    match plan.disposition {
        Disposition::Answer => {}
        Disposition::Conflict => text.push_str("The qualified sources disagree.\n\n"),
        Disposition::Clarification => {
            return Some(
                "Which concept or pair of concepts do you mean? Please name them explicitly."
                    .into(),
            )
        }
        Disposition::Insufficient => {
            return Some("I don’t have enough reviewed evidence to answer that question.".into())
        }
        Disposition::Unavailable => {
            return Some("I could not verify the active knowledge sources right now.".into())
        }
        Disposition::Unrecognized => return Some(String::new()),
    }
    let table = style == Style::ComparisonTable
        && plan.disposition == Disposition::Answer
        && !plan.units.is_empty()
        && plan
            .units
            .iter()
            .all(|unit| matches!(unit, Unit::AlignedContrast { .. }));
    if table {
        text.push_str("| First concept | Second concept |\n| :--- | :--- |\n");
    }
    let mut citations = Vec::new();
    for unit in &plan.units {
        if !text.is_empty() && !text.ends_with('\n') {
            text.push_str(if plan.units.len() > 1 { "\n" } else { " " });
        }
        if plan.intent == Some(super::Intent::Summary) && plan.units.len() > 1 {
            text.push_str("- ");
        }
        match unit {
            Unit::Clause(claim) => {
                let sentence = clause(&claim.claim.proposition, concepts)?;
                text.push_str(&capitalized(&sentence));
                text.push('.');
                append_markers(&mut text, claim, &mut citations);
            }
            Unit::AlignedContrast { first, second } => {
                let first_text = clause(&first.claim.proposition, concepts)?;
                let second_text = clause(&second.claim.proposition, concepts)?;
                if table {
                    text.push_str("| ");
                    text.push_str(&capitalized(&first_text).replace('|', "\\|"));
                    text.push('.');
                    append_markers(&mut text, first, &mut citations);
                    text.push_str(" | ");
                    text.push_str(&capitalized(&second_text).replace('|', "\\|"));
                    text.push('.');
                    append_markers(&mut text, second, &mut citations);
                    text.push_str(" |\n");
                } else if style == Style::SeparateContrast {
                    text.push_str(&capitalized(&first_text));
                    text.push('.');
                    append_markers(&mut text, first, &mut citations);
                    text.push_str(" By contrast, ");
                    text.push_str(&second_text);
                    text.push('.');
                    append_markers(&mut text, second, &mut citations);
                } else {
                    text.push_str(&capitalized(&first_text));
                    append_markers(&mut text, first, &mut citations);
                    text.push_str(", while ");
                    text.push_str(&second_text);
                    text.push('.');
                    append_markers(&mut text, second, &mut citations);
                }
            }
        }
        if text.len() > plan.output_budget {
            return None;
        }
    }
    if !plan.missing.is_empty() && plan.disposition == Disposition::Answer {
        text.push_str("\n\nSome reviewed claims lack active evidence.");
    }
    (text.len() <= plan.output_budget).then_some(text)
}

fn append_markers(text: &mut String, claim: &SupportedClaim, sources: &mut Vec<(&str, &str)>) {
    let mut emitted = Vec::new();
    for evidence in &claim.evidence {
        let key = (evidence.document, evidence.heading);
        let index = if let Some(index) = sources.iter().position(|s| *s == key) {
            index
        } else {
            sources.push(key);
            sources.len() - 1
        };
        if !emitted.contains(&index) {
            emitted.push(index);
            let _ = write!(text, " [{}]", index + 1);
        }
    }
}

fn capitalized(s: &str) -> String {
    let mut chars = s.chars();
    let mut text = String::with_capacity(s.len());
    if let Some(first) = chars.next() {
        text.extend(first.to_uppercase());
    }
    text.push_str(chars.as_str());
    text
}

fn clause(p: &Proposition, concepts: &[Concept]) -> Option<String> {
    let subject = concepts.iter().find(|c| c.id == p.subject)?;
    let object = match p.object {
        Object::Phrase(phrase) => String::from(phrase),
        Object::Concept(id) => concepts.iter().find(|c| c.id == id)?.surface.into(),
        Object::Quantity { value, unit } => format!("{value} {unit}"),
    };
    let (base, singular) = match p.predicate {
        Predicate::Definition | Predicate::Property => ("be", "is"),
        Predicate::Provides => ("provide", "provides"),
        Predicate::Permits => ("allow", "allows"),
        Predicate::Constrains => ("constrain", "constrains"),
        Predicate::Protects => ("protect against", "protects against"),
        Predicate::Establishes => ("establish", "establishes"),
        Predicate::Prevents => ("prevent", "prevents"),
        Predicate::PartOf => ("belong to", "belongs to"),
        Predicate::Contains => ("have", "has"),
        Predicate::Measures => ("measure", "measures"),
        Predicate::Starts => ("start", "starts"),
        Predicate::DependsOn => ("depend on", "depends on"),
        Predicate::Implies => ("imply", "implies"),
        Predicate::Holds => ("be", "is"),
        Predicate::Capacity => ("specify a capacity of", "specifies a capacity of"),
        Predicate::Reservation => ("specify a reservation of", "specifies a reservation of"),
    };
    let finite = match (base, subject.plural) {
        ("be", true) => "are",
        (_, true) => base,
        (_, false) => singular,
    };
    let negative = p.polarity == Polarity::Negative;
    let verb = match (p.modality, negative) {
        (Modality::Can, false) => format!("can {base}"),
        (Modality::Can, true) => format!("cannot {base}"),
        (Modality::Asserted, false) => String::from(finite),
        (Modality::Usually, false) => format!("usually {finite}"),
        (Modality::Asserted | Modality::Usually, true) => {
            let adverb = if p.modality == Modality::Usually {
                "usually "
            } else {
                ""
            };
            if base == "be" {
                format!("{finite} {adverb}not")
            } else {
                let auxiliary = if subject.plural { "do" } else { "does" };
                format!("{adverb}{auxiliary} not {base}")
            }
        }
    };
    let mut text = format!("{} {verb} {object}", subject.surface);
    if let Some(condition) = p.condition {
        let _ = write!(text, " {condition}");
    }
    if let Some(version) = p.version {
        let _ = write!(text, " in revision {version}");
    }
    Some(text)
}

pub(crate) fn render_thinking(
    conclusion: &crate::thinking::Conclusion,
    steps: &[crate::thinking::Evidence],
) -> String {
    use crate::thinking::Goal;
    use wiseowl_logic::BinaryOp;

    if let Some(proposition) = &conclusion.proposition {
        let mut answer = format!("{proposition} follows from the stated premises.");
        for rule in &conclusion.implications {
            let _ = write!(
                answer,
                "\n- {} implies {} (premise {}).",
                rule.from,
                rule.to,
                rule.premise as usize + 1,
            );
        }
        return answer;
    }

    let label = match conclusion.goal {
        Goal::Remaining | Goal::BudgetDifference => "Remaining capacity",
        Goal::FinalAmount => "Final amount",
        Goal::EqualShare => "Amount per recipient",
        Goal::Comparison => "Comparison",
        Goal::Conclusion => "Conclusion",
    };
    let mut answer = format!(
        "{label} · {}{}",
        crate::logic::format_value(conclusion.value),
        conclusion.unit.label(),
    );
    answer.push_str("\n\nVerified calculations");
    for step in steps {
        let operator = match step.operation {
            BinaryOp::Add => "+",
            BinaryOp::Subtract => "-",
            BinaryOp::Multiply => "×",
            BinaryOp::Divide => "÷",
            _ => continue,
        };
        let _ = write!(
            answer,
            "\n- {} · {}{} {operator} {}{} = {}{}",
            step.role,
            crate::logic::format_value(step.left),
            step.left_unit.label(),
            crate::logic::format_value(step.right),
            step.right_unit.label(),
            crate::logic::format_value(step.result),
            step.unit.label(),
        );
    }
    answer
}

pub(crate) fn render_grounded_thinking(
    knowledge: super::Knowledge,
    execution: &crate::thinking::Execution,
) -> (String, Option<String>) {
    use crate::thinking::grounded::{Premise, Rule};
    use wiseowl_logic::Value;
    let Ok(result) = &execution.result else {
        let error = execution.result.as_ref().unwrap_err();
        let explanation = (!execution.conflicts.is_empty()).then(|| {
            execution
                .conflicts
                .iter()
                .filter_map(|claim| {
                    let sentence = clause(&claim.claim.proposition, knowledge.concepts)?;
                    let source = claim.evidence.first()?;
                    Some(format!(
                        "- {}. [{} · revision {}]",
                        capitalized(&sentence),
                        source.document,
                        source.revision
                    ))
                })
                .collect::<Vec<_>>()
                .join("\n")
        });
        return (error.message().into(), explanation);
    };
    let Some(proof) = &execution.grounded else {
        return (render_thinking(result, &execution.steps), None);
    };
    let value = crate::logic::format_value(result.value);
    let text = match proof.rule {
        Rule::StartupAncestry => format!(
            "Yes. In the documented startup sequence, {} is indirectly involved in starting {}.",
            proof.subject, proof.object
        ),
        Rule::ScopedDependency => format!(
            "Yes. {} indirectly depends on {}.",
            capitalized(proof.subject),
            proof.object
        ),
        Rule::ComponentMembership => format!(
            "Yes. {} is an indirect component of {}.",
            capitalized(proof.subject),
            proof.object
        ),
        Rule::Conjunction => {
            let mut answer = format!(
                "Yes. The documented assignments hold together within {}.",
                proof.scope
            );
            for premise in proof.premises() {
                if let Premise::Qualified(claim) = premise {
                    if let Some(sentence) = clause(&claim.claim.proposition, knowledge.concepts) {
                        let _ = write!(answer, "\n- {}.", capitalized(&sentence));
                    }
                }
            }
            answer
        }
        Rule::ModusPonens => format!(
            "The qualified premises and forward implications establish {}.",
            proof.subject
        ),
        Rule::Difference => {
            let basis = if proof
                .premises()
                .any(|premise| matches!(premise, Premise::Remembered { .. }))
            {
                "Using your saved capacity, "
            } else if proof.conditional {
                "Using your assumed capacity, "
            } else {
                ""
            };
            let amount = result.unit.label();
            if let Some(deficit) = value.strip_prefix('-') {
                capitalized(&format!(
                    "{basis}the specified RAM budget is short by {deficit}{amount}."
                ))
            } else {
                format!("{basis}{value}{amount} of the specified RAM budget remains after the reservation.")
            }
        }
        Rule::Compare => format!(
            "{} {} {} have at least as much documented RAM as {}.",
            if result.value == Value::Boolean(true) {
                "Yes."
            } else {
                "No."
            },
            capitalized(proof.subject),
            if result.value == Value::Boolean(true) {
                "does"
            } else {
                "does not"
            },
            proof.object
        ),
        Rule::CapacityConstraint => format!(
            "{} {} {} within the capacity specified by {}.",
            if result.value == Value::Boolean(true) {
                "Yes."
            } else {
                "No."
            },
            capitalized(proof.subject),
            if result.value == Value::Boolean(true) {
                "fits"
            } else {
                "does not fit"
            },
            proof.object
        ),
    };
    let mut details = format!("{} · {}\n", proof.rule.label(), proof.scope);
    for premise in proof.premises() {
        match premise {
            Premise::Qualified(claim) => {
                if let Some(sentence) = clause(&claim.claim.proposition, knowledge.concepts) {
                    let _ = write!(details, "\n- {}.", capitalized(&sentence));
                    for attachment in &claim.evidence {
                        let _ = write!(
                            details,
                            " [{} · revision {}]",
                            attachment.document, attachment.revision
                        );
                    }
                }
            }
            Premise::Remembered { label, record } => {
                let _ = write!(
                    details,
                    "\n- Your saved RAM for {label} is {}{} (record {}, revision {}).",
                    crate::logic::format_value(record.value),
                    record.unit.label(),
                    record.id,
                    record.revision
                );
            }
            Premise::Assumption { value, unit } => {
                let _ = write!(
                    details,
                    "\n- This turn assumes a capacity of {}{}.",
                    crate::logic::format_value(*value),
                    unit.label()
                );
            }
        }
    }
    for step in &execution.steps {
        use wiseowl_logic::BinaryOp::*;
        let operator = match step.operation {
            Subtract => "-",
            Multiply => "*",
            Divide => "/",
            GreaterEqual => ">=",
            LessEqual => "<=",
            _ => continue,
        };
        let _ = write!(
            details,
            "\n- {}{} {operator} {}{} gives {}{}.",
            crate::logic::format_value(step.left),
            step.left_unit.label(),
            crate::logic::format_value(step.right),
            step.right_unit.label(),
            crate::logic::format_value(step.result),
            step.unit.label()
        );
    }
    if matches!(
        proof.rule,
        Rule::Difference | Rule::CapacityConstraint | Rule::Compare
    ) {
        details.push_str(
            "\n\nThis checks the specified budget. Actual free memory depends on runtime usage.",
        );
    }
    if proof.rule == Rule::StartupAncestry {
        details.push_str("\n\nThis follows the documented launch order. Service readiness depends on the running system.");
    }
    (text, Some(details))
}
