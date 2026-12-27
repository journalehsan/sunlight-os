use alloc::{format, vec, vec::Vec};

use super::*;
use wiseowl_muscle::{
    ConditionOp, InputSpec, MuscleError, QualificationStatus, RequestPattern, ResourceLimits, Step,
    ValueType,
};

pub const LEARNED_ID: &str = "thinking-sequential-percentage-v1";

/// Only the reviewed sequential-percentage role schema permits abstraction.
/// All calculation and verification steps come from the verified plan.
pub(super) fn abstract_plan(problem: &Problem, plan: &Plan) -> Option<Procedure> {
    if problem.goal != Goal::FinalAmount {
        return None;
    }
    let facts: Vec<_> = problem.facts().collect();
    if facts.iter().map(|fact| (fact.role, fact.unit)).ne([
        ("initial", Unit::Scalar),
        ("rise", Unit::Percent),
        ("fall", Unit::Percent),
    ]) {
        return None;
    }
    let inputs = facts
        .iter()
        .map(|fact| InputSpec::number(fact.role))
        .collect();
    let mut steps = Vec::new();
    for constraint in &problem.constraints {
        let (index, operation, threshold) = match *constraint {
            Constraint::AtLeast(index, threshold) => (index, ConditionOp::GreaterEqual, threshold),
            Constraint::AtMost(index, threshold) => (index, ConditionOp::LessEqual, threshold),
        };
        steps.push(Step::Assert {
            left: Operand::Input(index),
            operation,
            right: Operand::Literal(number(threshold)),
        });
    }
    for (output, step) in plan.steps.iter().enumerate() {
        steps.push(Step::Arithmetic {
            operation: step.operation,
            left: step.left.source,
            right: step.right.source,
            output,
        });
    }
    let Operand::Variable(output_variable) = plan.output.source else {
        return None;
    };
    let final_step = plan.steps.get(output_variable)?;
    let checked = plan.steps.len();
    steps.push(Step::Arithmetic {
        operation: inverse(final_step.operation)?,
        left: plan.output.source,
        right: final_step.right.source,
        output: checked,
    });
    steps.push(Step::Assert {
        left: Operand::Variable(checked),
        operation: ConditionOp::Equal,
        right: final_step.left.source,
    });
    steps.push(Step::Produce {
        variable: output_variable,
    });
    let candidate = Procedure {
        id: LEARNED_ID.into(),
        name: "Sequential percentage increase and decrease".into(),
        version: 1,
        supported_intent: "Final amount after a percentage increase and subsequent decrease".into(),
        patterns: vec![RequestPattern::new(english::COMPOUND_PATTERN)],
        inputs,
        domain: "Pure exact scalar arithmetic; no side effects or external access".into(),
        preconditions: vec![
            "Nonnegative amount and rise; decrease between 0 and 100 percent".into(),
        ],
        required_capabilities: vec!["owl.logic.v1".into()],
        intermediate_names: plan
            .steps
            .iter()
            .enumerate()
            .map(|(i, step)| format!("{} {}", step.role, i + 1))
            .chain(core::iter::once("Recovered increased amount".into()))
            .collect(),
        output_type: ValueType::Number,
        output_variable,
        postconditions: vec!["Produce the final amount after both changes".into()],
        verification_rules: vec![
            "Add the decrease back to recover the increased amount exactly".into(),
        ],
        resource_limits: ResourceLimits {
            max_steps: steps.len() as u16,
            max_intermediates: (plan.steps.len() + 1) as u16,
            max_trace: steps.len() as u16,
        },
        steps,
        provenance:
            "OWL-THINKING-01 verified plan; reviewed role schema v1; pure local computation".into(),
        qualification: QualificationStatus::Candidate,
        response_template: "Final amount · {result}".into(),
    };
    wiseowl_muscle::validate_procedure(&candidate).ok()?;
    Some(candidate)
}

/// Operator qualification for the one reviewed scope. This function never
/// changes an executable registry. Only the caller may publish a new revision.
pub fn qualify_candidate(procedure: &Procedure) -> Result<(), MuscleError> {
    if procedure.qualification != QualificationStatus::Candidate {
        return Err(MuscleError::Invalid(
            "qualification requires a candidate revision",
        ));
    }
    let reference = execute(
        RequestIdentity::default(),
        understand("Increase 10 by 10 percent then decrease by 10 percent").unwrap(),
        Policy::from_guidance(Profile::default(), MAX_WALL_US),
        &|| 0,
        &|| false,
    )
    .candidate
    .ok_or(MuscleError::VerificationFailed)?;
    let mut normalized = procedure.clone();
    normalized.version = 1;
    if normalized != reference {
        return Err(MuscleError::Invalid(
            "outside the reviewed scope or verification contract",
        ));
    }
    wiseowl_muscle::validate_procedure(procedure)?;
    let mut sandbox = Procedure::clone(procedure);
    sandbox.qualification = QualificationStatus::Enabled;
    let mut sandbox_registry = wiseowl_muscle::ProcedureRegistry::empty();
    sandbox_registry.register(sandbox)?;
    // Independent oracles include fractional inputs and both discount boundaries.
    for (input, expected) in [
        (
            "increase 48 by 50 percent then decrease by 25 percent",
            Some(number(54)),
        ),
        (
            "increase 2.5 by 20 percent then decrease by 10 percent",
            Some(Value::Number(
                Rational::new(27, 10).map_err(MuscleError::Logic)?,
            )),
        ),
        (
            "increase 300 by 0 percent then decrease by 0 percent",
            Some(number(300)),
        ),
        (
            "increase 40 by 25 percent then decrease by 100 percent",
            Some(number(0)),
        ),
        (
            "increase 0 by 25 percent then decrease by 60 percent",
            Some(number(0)),
        ),
        (
            "increase 24 by 20 percent then decrease by 101 percent",
            None,
        ),
        ("increase -1 by 20 percent then decrease by 1 percent", None),
        (
            "increase 60 by -2 percent then decrease by 10 percent",
            None,
        ),
    ] {
        match (sandbox_registry.execute_text(input, false), expected) {
            (Ok(Some(result)), Some(value)) if result.value == value => {}
            (Err(MuscleError::PreconditionFailed), None) => {}
            _ => return Err(MuscleError::VerificationFailed),
        }
    }
    Ok(())
}

/// Records only the arithmetic method and typed input slots. The registry's
/// qualification policy does not enable this family. Evidence acquisition
/// and revalidation must stay in the Thinking route.
pub(super) fn grounded_capacity_candidate(trace: &[Evidence]) -> Option<Procedure> {
    let subtract = trace.last()?;
    let capacity = subtract.left_unit;
    let reservation = trace.first()?.left_unit;
    let reservation = if trace.len() == 1 {
        subtract.right_unit
    } else {
        reservation
    };
    let mut steps = vec![
        Step::Assert {
            left: Operand::Input(0),
            operation: ConditionOp::GreaterEqual,
            right: Operand::Literal(number(0)),
        },
        Step::Assert {
            left: Operand::Input(1),
            operation: ConditionOp::GreaterEqual,
            right: Operand::Literal(number(0)),
        },
    ];
    let (right, output) = if trace.len() == 1 {
        (Operand::Input(1), 0)
    } else {
        let conversion = trace.first()?;
        steps.push(Step::Arithmetic {
            operation: conversion.operation,
            left: Operand::Input(1),
            right: Operand::Literal(number(1024)),
            output: 0,
        });
        (Operand::Variable(0), 1)
    };
    steps.extend([
        Step::Arithmetic {
            operation: Op::Subtract,
            left: Operand::Input(0),
            right,
            output,
        },
        Step::Assert {
            left: Operand::Variable(output),
            operation: ConditionOp::GreaterEqual,
            right: Operand::Literal(number(0)),
        },
        Step::Arithmetic {
            operation: Op::Add,
            left: Operand::Variable(output),
            right,
            output: output + 1,
        },
        Step::Assert {
            left: Operand::Variable(output + 1),
            operation: ConditionOp::Equal,
            right: Operand::Input(0),
        },
        Step::Produce { variable: output },
    ]);
    let unit_name = |unit: Unit| unit.label().trim().to_ascii_lowercase();
    let candidate = Procedure {
        id: format!("thinking-ram-budget-{}-{}-v1", unit_name(capacity), unit_name(reservation)),
        name: "Remaining RAM budget from verified inputs".into(),
        version: 1,
        supported_intent: "Calculate unallocated RAM in a specified budget".into(),
        patterns: vec![RequestPattern::new(&format!(
            "reserve {{reservation}} {} from {{capacity}} {}",
            unit_name(reservation), unit_name(capacity)
        ))],
        inputs: vec![InputSpec::number("capacity"), InputSpec::number("reservation")],
        domain: "Exact RAM budget arithmetic with binary units. Reviewed evidence must be rebound on each invocation.".into(),
        preconditions: vec!["Current compatible inputs and a reservation that fits the budget".into()],
        required_capabilities: vec!["owl.logic.v1".into()],
        intermediate_names: if output == 0 {
            vec!["Remaining budget".into(), "Recovered capacity".into()]
        } else {
            vec!["Normalized reservation".into(), "Remaining budget".into(), "Recovered capacity".into()]
        },
        output_type: ValueType::Number,
        output_variable: output,
        postconditions: vec!["Return the remaining budget in the capacity unit".into()],
        verification_rules: vec!["Add the normalized reservation back to recover the capacity".into()],
        resource_limits: ResourceLimits {
            max_steps: steps.len() as u16,
            max_intermediates: (output + 2) as u16,
            max_trace: steps.len() as u16,
        },
        steps,
        provenance: "OWL-THINKING-02 candidate. Requires independent evidence binding and lifecycle review before activation.".into(),
        qualification: QualificationStatus::Candidate,
        response_template: format!("Remaining RAM budget · {{result}}{}", capacity.label()),
    };
    wiseowl_muscle::validate_procedure(&candidate).ok()?;
    Some(candidate)
}
