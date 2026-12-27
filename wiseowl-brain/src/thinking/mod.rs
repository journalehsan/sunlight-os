//! Bounded request-local reasoning over exact, typed relations.

mod english;
pub mod grounded;
mod learning;
pub use english::understand;
pub use learning::{qualify_candidate, LEARNED_ID};
pub type ProcedureCandidate = wiseowl_muscle::Procedure;

use crate::guidance::{Availability, Capability, Profile, RequestIdentity};
use crate::memory_layers::WorkingValues;
use wiseowl_logic::{BinaryOp as Op, Error as LogicError, Rational, Value};
use wiseowl_muscle::{Operand, Procedure};

pub const MAX_NODES: usize = 16;
pub const MAX_STEPS: usize = 14;
pub const MAX_DEPTH: usize = 8;
pub const MAX_CANDIDATES: usize = 2;
pub const MAX_WALL_US: u64 = 50_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unit {
    Scalar,
    Percent,
    MiB,
    GiB,
    Truth,
}

impl Unit {
    pub fn label(self) -> &'static str {
        match self {
            Self::MiB => " MiB",
            Self::GiB => " GiB",
            Self::Percent => "%",
            _ => "",
        }
    }

    fn accepts(self, value: Value) -> bool {
        matches!(self, Self::Truth) == matches!(value, Value::Boolean(_))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Goal {
    Remaining,
    BudgetDifference,
    FinalAmount,
    EqualShare,
    Conclusion,
    Comparison,
}

#[derive(Debug, Clone, Copy)]
pub struct Fact {
    pub role: &'static str,
    pub value: Value,
    pub unit: Unit,
    /// This fact is a premise supplied on the current turn.
    pub premise: u8,
}

#[derive(Debug, Clone, Copy)]
enum Relation {
    Fact(Fact),
    PercentOf(usize, usize),
    Sum(usize, usize),
    Difference(usize, usize),
    CapacityDifference(usize, usize),
    Quotient(usize, usize),
    InUnit(usize, Unit),
    ModusPonens(usize, usize),
    And(usize, usize),
    Compare(usize, usize, Op),
}

#[derive(Debug, Clone, Copy)]
enum Constraint {
    AtLeast(usize, i128),
    AtMost(usize, i128),
}

#[derive(Debug, Clone)]
pub struct Implication {
    pub from: heapless::String<24>,
    pub to: heapless::String<24>,
    pub premise: u8,
}

#[derive(Debug, Clone)]
pub struct Problem {
    pub goal: Goal,
    goal_node: usize,
    relations: heapless::Vec<Relation, MAX_NODES>,
    constraints: heapless::Vec<Constraint, 8>,
    conclusion: Option<heapless::String<24>>,
    relations_evidence: heapless::Vec<Implication, 3>,
}

impl Problem {
    pub fn facts(&self) -> impl Iterator<Item = &Fact> {
        self.relations.iter().filter_map(|relation| match relation {
            Relation::Fact(fact) => Some(fact),
            _ => None,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    MissingPremise,
    UnknownConclusion,
    Ambiguous,
    Unsupported,
    Conflict,
    Units,
    Constraint,
    UnsatisfiedGoal,
    InvalidPlan,
    CapabilityUnavailable,
    IndexUnavailable,
    MemoryUnavailable,
    Scope,
    EvidenceChanged,
    Execution(LogicError),
    Verification,
    Limit,
    Timeout,
    Cancelled,
}

impl Failure {
    pub fn message(self) -> &'static str {
        match self {
            Self::UnknownConclusion => "The stated premises do not establish that conclusion.",
            Self::MissingPremise => "I need all the quantities or premises for this goal.",
            Self::Ambiguous => "Please specify the goal and the quantities or premises explicitly.",
            Self::Unsupported => {
                "This problem is outside my supported independent reasoning forms."
            }
            Self::Conflict => "The stated premises conflict.",
            Self::Units => "I need compatible units. Memory amounts can use MiB or GiB.",
            Self::UnsatisfiedGoal => {
                "The calculation completed, but the stated allocation exceeds the available amount."
            }
            Self::Constraint => "The stated values do not satisfy the problem’s constraints.",
            Self::InvalidPlan => "I could not construct a valid plan for that goal.",
            Self::CapabilityUnavailable => "The required Logic capability is unavailable.",
            Self::IndexUnavailable => "I could not read the required qualified sources.",
            Self::MemoryUnavailable => "I could not read the requested personal memory.",
            Self::Scope => "The available premises do not share the required scope or conditions.",
            Self::EvidenceChanged => {
                "A required source or memory record changed during verification. Please retry."
            }
            Self::Execution(LogicError::DivisionByZero) => "I cannot divide by zero.",
            Self::Execution(_) => "The exact Logic operation failed.",
            Self::Verification => "I could not verify the requested result.",
            Self::Limit => "This problem exceeds my reasoning limits.",
            Self::Timeout => "The reasoning request exceeded its time budget.",
            Self::Cancelled => "The reasoning request was cancelled.",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Stage {
    Understood = 1,
    Planned = 2,
    CheckedConstraints = 3,
    Calculated = 4,
    Verified = 5,
    Revised = 6,
    Ready = 7,
    Completed = 8,
    Failed = 9,
    Cancelled = 10,
    Retrieved = 11,
    RetrievedMissing = 12,
    EvidenceChecked = 13,
}

impl Stage {
    pub fn decode(tag: u8) -> Option<Self> {
        Some(match tag {
            1 => Self::Understood,
            2 => Self::Planned,
            3 => Self::CheckedConstraints,
            4 => Self::Calculated,
            5 => Self::Verified,
            6 => Self::Revised,
            7 => Self::Ready,
            8 => Self::Completed,
            9 => Self::Failed,
            10 => Self::Cancelled,
            11 => Self::Retrieved,
            12 => Self::RetrievedMissing,
            13 => Self::EvidenceChecked,
            _ => return None,
        })
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Understood => "Problem understood",
            Self::Planned => "Solution plan prepared",
            Self::CheckedConstraints => "Input constraints checked",
            Self::Calculated => "Plan steps executed",
            Self::Verified => "Requested result verified",
            Self::Revised => "Plan revised for compatible units",
            Self::Ready => "Verified answer ready",
            Self::Completed => "Independent Thinking complete",
            Self::Failed => "Independent Thinking stopped",
            Self::Cancelled => "Independent Thinking cancelled",
            Self::Retrieved => "Initial qualified evidence retrieved",
            Self::RetrievedMissing => "Additional evidence retrieved",
            Self::EvidenceChecked => "Evidence revisions checked",
        }
    }
}

pub const MAX_EVENTS: usize = 12;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Event {
    pub stage: Stage,
    pub elapsed_us: u32,
}

#[derive(Debug, Clone, Copy)]
struct TypedOperand {
    source: Operand,
    unit: Unit,
}

impl TypedOperand {
    const fn integer(value: i128) -> Self {
        Self {
            source: Operand::Literal(Value::Number(Rational::integer(value))),
            unit: Unit::Scalar,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct PlanStep {
    pub capability: Capability,
    pub operation: Op,
    left: TypedOperand,
    right: TypedOperand,
    pub output_unit: Unit,
    pub role: &'static str,
}

#[derive(Debug)]
pub struct Plan {
    pub identity: RequestIdentity,
    pub goal: Goal,
    pub steps: heapless::Vec<PlanStep, MAX_STEPS>,
    output: TypedOperand,
}

#[derive(Debug, Clone, Copy)]
pub struct Evidence {
    pub role: &'static str,
    pub operation: Op,
    pub left: Value,
    pub left_unit: Unit,
    pub right: Value,
    pub right_unit: Unit,
    pub result: Value,
    pub unit: Unit,
}

#[derive(Debug)]
pub struct Conclusion {
    pub goal: Goal,
    pub value: Value,
    pub unit: Unit,
    pub proposition: Option<heapless::String<24>>,
    pub implications: heapless::Vec<Implication, 3>,
}

#[derive(Debug, Default)]
pub struct Metrics {
    pub candidates: u8,
    pub relation_visits: u8,
    pub logic_calls: u8,
    pub verification_calls: u8,
    pub value_peak: u8,
    pub value_storage_bytes: usize,
    pub planning_us: u64,
    pub execution_us: u64,
    pub verification_us: u64,
    pub abstraction_us: u64,
    pub context_items_after_cleanup: u32,
    pub context_pins_after_cleanup: u32,
}

#[derive(Debug)]
pub struct Execution {
    pub identity: RequestIdentity,
    pub events: heapless::Vec<Event, MAX_EVENTS>,
    pub steps: heapless::Vec<Evidence, MAX_STEPS>,
    pub rejected_candidate: Option<Failure>,
    pub accepted_candidate: Option<&'static str>,
    pub metrics: Metrics,
    pub result: Result<Conclusion, Failure>,
    pub candidate: Option<Procedure>,
    pub grounded: Option<alloc::boxed::Box<grounded::Proof>>,
    pub conflicts: alloc::vec::Vec<crate::synthesis::SupportedClaim>,
}

impl Execution {
    fn new(identity: RequestIdentity) -> Self {
        Self {
            identity,
            events: heapless::Vec::new(),
            steps: heapless::Vec::new(),
            rejected_candidate: None,
            accepted_candidate: None,
            metrics: Metrics::default(),
            result: Err(Failure::InvalidPlan),
            candidate: None,
            grounded: None,
            conflicts: alloc::vec::Vec::new(),
        }
    }

    fn record(&mut self, stage: Stage, elapsed: u64) {
        use Stage::*;
        let prior = self.events.last().map(|event| event.stage);
        let valid = matches!(
            (prior, stage),
            (None, Understood | Failed | Cancelled)
                | (Some(Understood), Revised | Planned | Retrieved)
                | (
                    Some(Retrieved),
                    RetrievedMissing | Revised | Planned | EvidenceChecked
                )
                | (Some(RetrievedMissing), Revised | Planned | EvidenceChecked)
                | (Some(Revised), Planned)
                | (Some(Planned), CheckedConstraints)
                | (Some(CheckedConstraints), Calculated)
                | (Some(Calculated), Verified | EvidenceChecked)
                | (Some(EvidenceChecked), Verified)
                | (Some(Verified), Ready)
                | (Some(Ready), Completed)
        ) || matches!(stage, Failed | Cancelled)
            && !matches!(prior, Some(Completed | Failed | Cancelled));
        assert!(valid, "invalid Thinking lifecycle transition");
        self.events
            .push(Event {
                stage,
                elapsed_us: elapsed.min(u32::MAX as u64) as u32,
            })
            .expect("bounded Thinking lifecycle");
    }
}

struct Planner<'a> {
    problem: &'a Problem,
    steps: heapless::Vec<PlanStep, MAX_STEPS>,
    mapped: [Option<TypedOperand>; MAX_NODES],
    active: u16,
    convert: bool,
    visits: &'a mut u8,
}

impl Planner<'_> {
    fn lower(&mut self, node: usize, depth: usize) -> Result<TypedOperand, Failure> {
        let relation = *self
            .problem
            .relations
            .get(node)
            .ok_or(Failure::InvalidPlan)?;
        if depth > MAX_DEPTH {
            return Err(Failure::Limit);
        }
        if let Some(operand) = self.mapped[node] {
            return Ok(operand);
        }
        if self.active & (1 << node) != 0 {
            return Err(Failure::InvalidPlan);
        }
        self.active |= 1 << node;
        *self.visits += 1;
        let output = match relation {
            Relation::Fact(fact) => TypedOperand {
                source: Operand::Input(node),
                unit: fact.unit,
            },
            Relation::PercentOf(amount, percent) => {
                let left = self.lower(amount, depth + 1)?;
                let right = self.lower(percent, depth + 1)?;
                if right.unit != Unit::Percent || matches!(left.unit, Unit::Percent | Unit::Truth) {
                    return Err(Failure::Units);
                }
                let rate = self.emit(
                    Op::Divide,
                    right,
                    TypedOperand::integer(100),
                    Unit::Scalar,
                    "Rate",
                )?;
                self.emit(Op::Multiply, left, rate, left.unit, "Percentage amount")?
            }
            Relation::Sum(a, b) | Relation::Difference(a, b) => {
                let mut left = self.lower(a, depth + 1)?;
                let right = self.lower(b, depth + 1)?;
                if left.unit != right.unit {
                    left = self.convert(left, right.unit)?;
                }
                if matches!(left.unit, Unit::Truth | Unit::Percent) {
                    return Err(Failure::Units);
                }
                let op = if matches!(relation, Relation::Sum(..)) {
                    Op::Add
                } else {
                    Op::Subtract
                };
                self.emit(
                    op,
                    left,
                    right,
                    right.unit,
                    if op == Op::Add {
                        "Increased amount"
                    } else {
                        "Difference"
                    },
                )?
            }
            Relation::InUnit(node, unit) => {
                let operand = self.lower(node, depth + 1)?;
                if operand.unit == unit {
                    operand
                } else {
                    self.convert(operand, unit)?
                }
            }
            Relation::Quotient(a, b) => {
                let left = self.lower(a, depth + 1)?;
                let right = self.lower(b, depth + 1)?;
                if left.unit != Unit::Scalar || right.unit != Unit::Scalar {
                    return Err(Failure::Units);
                }
                self.emit(Op::Divide, left, right, Unit::Scalar, "Equal share")?
            }
            Relation::CapacityDifference(a, b) => {
                let left = self.lower(a, depth + 1)?;
                let mut right = self.lower(b, depth + 1)?;
                if left.unit != right.unit {
                    right = self.convert(right, left.unit)?;
                }
                if !matches!(left.unit, Unit::MiB | Unit::GiB) {
                    return Err(Failure::Units);
                }
                self.emit(Op::Subtract, left, right, left.unit, "Remaining budget")?
            }
            Relation::Compare(a, b, op) => {
                let left = self.lower(a, depth + 1)?;
                let mut right = self.lower(b, depth + 1)?;
                if left.unit != right.unit {
                    right = self.convert(right, left.unit)?;
                }
                if !matches!(left.unit, Unit::MiB | Unit::GiB) {
                    return Err(Failure::Units);
                }
                self.emit(op, left, right, Unit::Truth, "Compare exact quantities")?
            }
            Relation::ModusPonens(a, b) | Relation::And(a, b) => {
                let left = self.lower(a, depth + 1)?;
                let right = self.lower(b, depth + 1)?;
                if left.unit != Unit::Truth || right.unit != Unit::Truth {
                    return Err(Failure::InvalidPlan);
                }
                self.emit(
                    Op::And,
                    left,
                    right,
                    Unit::Truth,
                    if matches!(relation, Relation::ModusPonens(..)) {
                        "Apply stated implication"
                    } else {
                        "Combine supporting premises"
                    },
                )?
            }
        };
        self.active &= !(1 << node);
        self.mapped[node] = Some(output);
        Ok(output)
    }

    fn convert(&mut self, source: TypedOperand, target: Unit) -> Result<TypedOperand, Failure> {
        if !self.convert {
            return Err(Failure::Units);
        }
        let op = match (source.unit, target) {
            (Unit::GiB, Unit::MiB) => Op::Multiply,
            (Unit::MiB, Unit::GiB) => Op::Divide,
            _ => return Err(Failure::Units),
        };
        self.emit(
            op,
            source,
            TypedOperand::integer(1024),
            target,
            "Binary unit conversion",
        )
    }

    fn emit(
        &mut self,
        operation: Op,
        left: TypedOperand,
        right: TypedOperand,
        output_unit: Unit,
        role: &'static str,
    ) -> Result<TypedOperand, Failure> {
        let index = self.steps.len();
        self.steps
            .push(PlanStep {
                capability: Capability::Logic,
                operation,
                left,
                right,
                output_unit,
                role,
            })
            .map_err(|_| Failure::Limit)?;
        Ok(TypedOperand {
            source: Operand::Variable(index),
            unit: output_unit,
        })
    }
}

#[derive(Clone, Copy)]
pub struct Policy {
    pub candidates: usize,
    pub steps: usize,
    pub wall_us: u64,
    pub logic: Availability,
}

impl Policy {
    pub fn from_guidance(profile: Profile<'_>, remaining_us: u64) -> Self {
        Self {
            candidates: MAX_CANDIDATES,
            steps: MAX_STEPS,
            wall_us: remaining_us.min(MAX_WALL_US),
            logic: profile.availability(Capability::Logic, Availability::Unavailable),
        }
    }
}

pub fn execute(
    identity: RequestIdentity,
    problem: Result<Problem, Failure>,
    policy: Policy,
    clock: &impl Fn() -> u64,
    cancelled: &impl Fn() -> bool,
) -> Execution {
    let start = clock();
    execute_bound(
        Execution::new(identity),
        problem,
        policy,
        &|| clock().saturating_sub(start),
        cancelled,
        || Ok(false),
    )
}

fn execute_bound(
    mut run: Execution,
    problem: Result<Problem, Failure>,
    policy: Policy,
    elapsed: &impl Fn() -> u64,
    cancelled: &impl Fn() -> bool,
    verify_inputs: impl FnOnce() -> Result<bool, Failure>,
) -> Execution {
    let identity = run.identity;
    run.result = (|| {
        if cancelled() {
            return Err(Failure::Cancelled);
        }
        let problem = problem?;
        if run.events.is_empty() {
            run.record(Stage::Understood, elapsed());
        }
        let execution_epoch = elapsed();
        let checkpoint = || {
            if cancelled() {
                Err(Failure::Cancelled)
            } else if elapsed().saturating_sub(execution_epoch) >= policy.wall_us.min(MAX_WALL_US) {
                Err(Failure::Timeout)
            } else {
                Ok(())
            }
        };
        if policy.logic != Availability::Ready {
            return Err(Failure::CapabilityUnavailable);
        }
        let planning_start = elapsed();
        let mut selected = None;
        for attempt in 0..policy.candidates.min(MAX_CANDIDATES) {
            checkpoint()?;
            run.metrics.candidates += 1;
            let mut planner = Planner {
                problem: &problem,
                steps: heapless::Vec::new(),
                mapped: [None; MAX_NODES],
                active: 0,
                convert: attempt > 0,
                visits: &mut run.metrics.relation_visits,
            };
            match planner.lower(problem.goal_node, 1) {
                Ok(output) => {
                    if planner.steps.len() > policy.steps.min(MAX_STEPS) {
                        return Err(Failure::Limit);
                    }
                    selected = Some(Plan {
                        identity,
                        goal: problem.goal,
                        steps: planner.steps,
                        output,
                    });
                    if attempt > 0 {
                        run.record(Stage::Revised, elapsed());
                    }
                    run.accepted_candidate = Some(if attempt == 0 {
                        "direct typed dependencies"
                    } else {
                        "convert compatible binary units"
                    });
                    break;
                }
                Err(Failure::Units) if attempt == 0 => {
                    run.rejected_candidate = Some(Failure::Units)
                }
                Err(error) => return Err(error),
            }
        }
        run.metrics.planning_us = elapsed().saturating_sub(planning_start);
        let plan = selected.ok_or(Failure::Limit)?;
        run.record(Stage::Planned, elapsed());
        let execution_start = elapsed();
        let mut values = WorkingValues::<Value, MAX_STEPS>::default();
        run.metrics.value_storage_bytes = core::mem::size_of_val(&values);
        for condition in &problem.constraints {
            checkpoint()?;
            let (node, op, threshold) = match *condition {
                Constraint::AtLeast(node, bound) => (node, Op::GreaterEqual, bound),
                Constraint::AtMost(node, bound) => (node, Op::LessEqual, bound),
            };
            let input = resolve(&problem, &values, Operand::Input(node))?;
            run.metrics.logic_calls += 1;
            if crate::logic::compute_binary(op, input, number(threshold))
                .map_err(Failure::Execution)?
                != Value::Boolean(true)
            {
                return Err(Failure::Constraint);
            }
        }
        run.record(Stage::CheckedConstraints, elapsed());
        for step in &plan.steps {
            checkpoint()?;
            if !crate::guidance::Strategy::Thinking
                .required()
                .contains(&step.capability)
            {
                return Err(Failure::InvalidPlan);
            }
            let left = resolve(&problem, &values, step.left.source)?;
            let right = resolve(&problem, &values, step.right.source)?;
            if !step.left.unit.accepts(left) || !step.right.unit.accepts(right) {
                return Err(Failure::InvalidPlan);
            }
            run.metrics.logic_calls += 1;
            let result = crate::logic::compute_binary(step.operation, left, right)
                .map_err(Failure::Execution)?;
            if !step.output_unit.accepts(result) {
                return Err(Failure::Verification);
            }
            values.push(result).map_err(|_| Failure::Limit)?;
            run.metrics.value_peak = values.len() as u8;
            run.steps
                .push(Evidence {
                    role: step.role,
                    operation: step.operation,
                    left,
                    left_unit: step.left.unit,
                    right,
                    right_unit: step.right.unit,
                    result,
                    unit: step.output_unit,
                })
                .map_err(|_| Failure::Limit)?;
        }
        run.metrics.execution_us = elapsed().saturating_sub(execution_start);
        run.record(Stage::Calculated, elapsed());
        checkpoint()?;
        let verification_start = elapsed();
        let value = resolve(&problem, &values, plan.output.source)?;
        let final_step = run.steps.last().ok_or(Failure::Verification)?;
        if plan.identity != identity
            || plan.goal != problem.goal
            || plan.output.source != Operand::Variable(run.steps.len() - 1)
            || final_step.result != value
        {
            return Err(Failure::Verification);
        }
        if let Some(inverse) = inverse(final_step.operation) {
            run.metrics.verification_calls += 1;
            let recovered = crate::logic::compute_binary(inverse, value, final_step.right)
                .map_err(Failure::Execution)?;
            if recovered != final_step.left {
                return Err(Failure::Verification);
            }
        } else if problem.goal == Goal::Comparison {
            run.metrics.verification_calls += 1;
            let (left, op, right) = match final_step.operation {
                Op::GreaterEqual => (final_step.right, Op::LessEqual, final_step.left),
                Op::LessEqual => (final_step.right, Op::GreaterEqual, final_step.left),
                _ => return Err(Failure::Verification),
            };
            if crate::logic::compute_binary(op, left, right).map_err(Failure::Execution)? != value {
                return Err(Failure::Verification);
            }
        } else if problem.goal != Goal::Conclusion || value != Value::Boolean(true) {
            return Err(Failure::Verification);
        }
        if matches!(problem.goal, Goal::Remaining | Goal::EqualShare) {
            run.metrics.verification_calls += 1;
            if crate::logic::compute_binary(Op::GreaterEqual, value, number(0))
                .map_err(Failure::Execution)?
                != Value::Boolean(true)
            {
                return Err(Failure::UnsatisfiedGoal);
            }
        }
        run.metrics.verification_us = elapsed().saturating_sub(verification_start);
        checkpoint()?;
        let verified_epoch = elapsed();
        if verify_inputs()? {
            run.metrics.verification_calls += 1;
            run.record(Stage::EvidenceChecked, elapsed());
        }
        let verification_io = elapsed().saturating_sub(verified_epoch);
        let execution_epoch = execution_epoch.saturating_add(verification_io);
        let checkpoint = || {
            if cancelled() {
                Err(Failure::Cancelled)
            } else if elapsed().saturating_sub(execution_epoch) >= policy.wall_us.min(MAX_WALL_US) {
                Err(Failure::Timeout)
            } else {
                Ok(())
            }
        };
        run.record(Stage::Verified, elapsed());
        checkpoint()?;
        let abstraction_start = elapsed();
        run.candidate = learning::abstract_plan(&problem, &plan);
        run.metrics.abstraction_us = elapsed().saturating_sub(abstraction_start);
        checkpoint()?;
        run.record(Stage::Ready, elapsed());
        Ok(Conclusion {
            goal: plan.goal,
            value,
            unit: plan.output.unit,
            proposition: problem.conclusion,
            implications: problem.relations_evidence,
        })
    })();
    let terminal = match run.result {
        Ok(_) => Stage::Completed,
        Err(Failure::Cancelled) => Stage::Cancelled,
        Err(_) => Stage::Failed,
    };
    if run.result.is_err() {
        run.candidate = None;
    }
    run.record(terminal, elapsed());
    run
}

fn resolve(
    problem: &Problem,
    values: &WorkingValues<Value, MAX_STEPS>,
    operand: Operand,
) -> Result<Value, Failure> {
    match operand {
        Operand::Input(node) => match problem.relations.get(node) {
            Some(Relation::Fact(fact)) => Some(fact.value),
            _ => None,
        },
        Operand::Variable(index) => values.get(index).copied(),
        Operand::Literal(value) => Some(value),
    }
    .ok_or(Failure::InvalidPlan)
}

const fn number(value: i128) -> Value {
    Value::Number(Rational::integer(value))
}

fn inverse(op: Op) -> Option<Op> {
    match op {
        Op::Add => Some(Op::Subtract),
        Op::Subtract => Some(Op::Add),
        Op::Divide => Some(Op::Multiply),
        _ => None,
    }
}
