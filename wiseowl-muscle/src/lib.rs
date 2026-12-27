#![cfg_attr(target_os = "none", no_std)]

//! Wise Owl's bounded procedural-memory capability.
//!
//! Procedures are reviewed data, not programs.  Matching is exact over a small
//! set of normalized templates, binding is typed, and execution is limited to
//! the operation enum below.  This crate deliberately has no language-model,
//! network, shell, or dynamic-evaluation dependency.

extern crate alloc;

#[cfg(test)]
extern crate std;

pub mod persistence;
mod wire;

use alloc::{format, string::String, vec, vec::Vec};
use core::fmt;

use wiseowl_logic::{compute_binary, BinaryOp, Error as LogicError, Rational, Value};

pub const PROCEDURE_SCHEMA_VERSION: u16 = 1;
pub const MAX_PROCEDURES: usize = 64;
pub const MAX_INPUTS: usize = 8;
pub const MAX_STEPS: usize = 32;
pub const MAX_INTERMEDIATES: usize = 32;
pub const MAX_TRACE: usize = 64;
pub const MAX_TEMPLATE_BYTES: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QualificationStatus {
    Draft,
    Candidate,
    Validated,
    Enabled,
    Rejected,
    Deprecated,
}

impl QualificationStatus {
    fn tag(self) -> u8 {
        match self {
            Self::Draft => 1,
            Self::Candidate => 2,
            Self::Validated => 3,
            Self::Enabled => 4,
            Self::Rejected => 5,
            Self::Deprecated => 6,
        }
    }
    fn from_tag(tag: u8) -> Option<Self> {
        Some(match tag {
            1 => Self::Draft,
            2 => Self::Candidate,
            3 => Self::Validated,
            4 => Self::Enabled,
            5 => Self::Rejected,
            6 => Self::Deprecated,
            _ => return None,
        })
    }
    pub fn executable(self) -> bool {
        self == Self::Enabled
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueType {
    Number,
    Boolean,
}

impl ValueType {
    fn tag(self) -> u8 {
        match self {
            Self::Number => 1,
            Self::Boolean => 2,
        }
    }
    fn from_tag(tag: u8) -> Option<Self> {
        Some(match tag {
            1 => Self::Number,
            2 => Self::Boolean,
            _ => return None,
        })
    }
    fn accepts(self, value: Value) -> bool {
        matches!(
            (self, value),
            (Self::Number, Value::Number(_)) | (Self::Boolean, Value::Boolean(_))
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputSpec {
    pub name: String,
    pub value_type: ValueType,
    pub required: bool,
    pub min: Option<i128>,
    pub max: Option<i128>,
}

impl InputSpec {
    pub fn number(name: &str) -> Self {
        Self {
            name: name.into(),
            value_type: ValueType::Number,
            required: true,
            min: None,
            max: None,
        }
    }
    pub fn boolean(name: &str) -> Self {
        Self {
            name: name.into(),
            value_type: ValueType::Boolean,
            required: true,
            min: None,
            max: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequestPattern {
    pub template: String,
}

impl RequestPattern {
    pub fn new(template: &str) -> Self {
        Self {
            template: template.into(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Operand {
    Input(usize),
    Variable(usize),
    Literal(Value),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConditionOp {
    Equal,
    NotEqual,
    Less,
    LessEqual,
    Greater,
    GreaterEqual,
}

impl ConditionOp {
    fn logic(self) -> BinaryOp {
        match self {
            Self::Equal => BinaryOp::Equal,
            Self::NotEqual => BinaryOp::NotEqual,
            Self::Less => BinaryOp::Less,
            Self::LessEqual => BinaryOp::LessEqual,
            Self::Greater => BinaryOp::Greater,
            Self::GreaterEqual => BinaryOp::GreaterEqual,
        }
    }
    fn tag(self) -> u8 {
        match self {
            Self::Equal => 1,
            Self::NotEqual => 2,
            Self::Less => 3,
            Self::LessEqual => 4,
            Self::Greater => 5,
            Self::GreaterEqual => 6,
        }
    }
    fn from_tag(tag: u8) -> Option<Self> {
        Some(match tag {
            1 => Self::Equal,
            2 => Self::NotEqual,
            3 => Self::Less,
            4 => Self::LessEqual,
            5 => Self::Greater,
            6 => Self::GreaterEqual,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    ReadInput {
        input: usize,
        variable: usize,
    },
    Arithmetic {
        operation: BinaryOp,
        left: Operand,
        right: Operand,
        output: usize,
    },
    Assert {
        left: Operand,
        operation: ConditionOp,
        right: Operand,
    },
    Compare {
        left: Operand,
        operation: ConditionOp,
        right: Operand,
        output: usize,
    },
    Produce {
        variable: usize,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResourceLimits {
    pub max_steps: u16,
    pub max_intermediates: u16,
    pub max_trace: u16,
}

impl Default for ResourceLimits {
    fn default() -> Self {
        Self {
            max_steps: MAX_STEPS as u16,
            max_intermediates: MAX_INTERMEDIATES as u16,
            max_trace: MAX_TRACE as u16,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Procedure {
    pub id: String,
    pub name: String,
    pub version: u16,
    pub supported_intent: String,
    pub patterns: Vec<RequestPattern>,
    pub inputs: Vec<InputSpec>,
    pub domain: String,
    pub preconditions: Vec<String>,
    pub steps: Vec<Step>,
    pub required_capabilities: Vec<String>,
    pub intermediate_names: Vec<String>,
    pub output_type: ValueType,
    pub output_variable: usize,
    pub postconditions: Vec<String>,
    pub verification_rules: Vec<String>,
    pub resource_limits: ResourceLimits,
    pub provenance: String,
    pub qualification: QualificationStatus,
    /// A constrained presentation template. Only `{input-name}` and `{result}`
    /// substitutions are performed; it is never evaluated as code.
    pub response_template: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MuscleError {
    Invalid(&'static str),
    Duplicate,
    NotFound,
    NotExecutable,
    MissingInput(String),
    Ambiguous,
    TypeMismatch,
    PreconditionFailed,
    VerificationFailed,
    LimitExceeded(&'static str),
    Logic(LogicError),
}

impl fmt::Display for MuscleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Self::Invalid(s) => *s,
            Self::Duplicate => "duplicate procedure",
            Self::NotFound => "procedure not found",
            Self::NotExecutable => "procedure is not qualified for execution",
            Self::MissingInput(s) => return write!(f, "missing input: {s}"),
            Self::Ambiguous => "ambiguous procedure match",
            Self::TypeMismatch => "procedure input type mismatch",
            Self::PreconditionFailed => "procedure precondition failed",
            Self::VerificationFailed => "procedure verification failed",
            Self::LimitExceeded(s) => *s,
            Self::Logic(e) => return write!(f, "{e}"),
        };
        f.write_str(text)
    }
}

impl From<LogicError> for MuscleError {
    fn from(value: LogicError) -> Self {
        Self::Logic(value)
    }
}

pub type Bindings = Vec<(String, Value)>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MatchCandidate {
    pub procedure_id: String,
    pub version: u16,
    pub bindings: Bindings,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Discovery {
    NoMatch,
    Match(MatchCandidate),
    MissingInput { procedure_id: String, input: String },
    Ambiguous(Vec<MatchCandidate>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExecutionStep {
    pub index: u16,
    pub operation: String,
    pub result: Option<Value>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExecutionResult {
    pub procedure_id: String,
    pub procedure_version: u16,
    pub value: Value,
    pub response: String,
    pub trace: Vec<ExecutionStep>,
}

pub struct ProcedureRegistry {
    procedures: Vec<Procedure>,
}

impl ProcedureRegistry {
    pub fn empty() -> Self {
        Self {
            procedures: Vec::new(),
        }
    }
    pub fn reviewed() -> Self {
        let mut registry = Self::empty();
        for procedure in reviewed_procedures() {
            let _ = registry.register(procedure);
        }
        registry
    }
    pub fn procedures(&self) -> &[Procedure] {
        &self.procedures
    }
    pub fn register(&mut self, procedure: Procedure) -> Result<(), MuscleError> {
        validate_procedure(&procedure)?;
        if self
            .procedures
            .iter()
            .any(|p| p.id == procedure.id && p.version == procedure.version)
        {
            return Err(MuscleError::Duplicate);
        }
        if self.procedures.len() >= MAX_PROCEDURES {
            return Err(MuscleError::LimitExceeded("procedure registry limit"));
        }
        self.procedures.push(procedure);
        Ok(())
    }
    pub fn replace(&mut self, procedure: Procedure) -> Result<(), MuscleError> {
        validate_procedure(&procedure)?;
        let Some(index) = self.procedures.iter().position(|p| p.id == procedure.id) else {
            return self.register(procedure);
        };
        if procedure.version <= self.procedures[index].version {
            return Err(MuscleError::Invalid("procedure version must increase"));
        }
        self.procedures[index] = procedure;
        Ok(())
    }
    pub fn set_status(&mut self, id: &str, status: QualificationStatus) -> Result<(), MuscleError> {
        let p = self
            .procedures
            .iter_mut()
            .find(|p| p.id == id)
            .ok_or(MuscleError::NotFound)?;
        p.qualification = status;
        Ok(())
    }
    pub fn discover(&self, input: &str) -> Discovery {
        let source = normalize(input);
        let mut matches = Vec::new();
        for p in self
            .procedures
            .iter()
            .filter(|p| p.qualification.executable())
        {
            for pattern in &p.patterns {
                if let Some(bindings) = match_pattern(pattern, &p.inputs, &source) {
                    matches.push(MatchCandidate {
                        procedure_id: p.id.clone(),
                        version: p.version,
                        bindings,
                    });
                    break;
                }
            }
        }
        if matches.len() == 1 {
            return Discovery::Match(matches.remove(0));
        }
        if matches.len() > 1 {
            return Discovery::Ambiguous(matches);
        }
        // Partial recognition is deliberately narrow: only a complete intent
        // prefix with a missing named field is eligible for clarification.
        for p in self
            .procedures
            .iter()
            .filter(|p| p.qualification.executable())
        {
            for pattern in &p.patterns {
                if let Some(input_name) = partial_missing_input(pattern, &source) {
                    return Discovery::MissingInput {
                        procedure_id: p.id.clone(),
                        input: input_name,
                    };
                }
            }
        }
        Discovery::NoMatch
    }
    pub fn execute_text(
        &self,
        input: &str,
        keep_trace: bool,
    ) -> Result<Option<ExecutionResult>, MuscleError> {
        let discovery = self.discover(input);
        match discovery {
            Discovery::NoMatch => Ok(None),
            Discovery::MissingInput { input, .. } => Err(MuscleError::MissingInput(input)),
            Discovery::Ambiguous(_) => Err(MuscleError::Ambiguous),
            Discovery::Match(candidate) => self.execute_match(&candidate, keep_trace).map(Some),
        }
    }

    pub fn execute_match(
        &self,
        candidate: &MatchCandidate,
        keep_trace: bool,
    ) -> Result<ExecutionResult, MuscleError> {
        let procedure = self
            .procedures
            .iter()
            .find(|p| p.id == candidate.procedure_id && p.version == candidate.version)
            .ok_or(MuscleError::NotFound)?;
        execute(procedure, &candidate.bindings, keep_trace)
    }
}

pub fn validate_procedure(p: &Procedure) -> Result<(), MuscleError> {
    if p.id.is_empty() || p.id.len() > 64 || p.name.is_empty() || p.version == 0 {
        return Err(MuscleError::Invalid("procedure identity"));
    }
    if p.patterns.is_empty()
        || p.patterns.len() > 16
        || p.inputs.is_empty()
        || p.inputs.len() > MAX_INPUTS
    {
        return Err(MuscleError::Invalid("procedure shape"));
    }
    if p.steps.is_empty() || p.steps.len() > MAX_STEPS {
        return Err(MuscleError::LimitExceeded("procedure steps"));
    }
    if p.intermediate_names.len() > MAX_INTERMEDIATES
        || p.resource_limits.max_steps as usize > MAX_STEPS
        || p.resource_limits.max_intermediates as usize > MAX_INTERMEDIATES
        || p.resource_limits.max_trace as usize > MAX_TRACE
        || p.resource_limits.max_steps == 0
        || p.resource_limits.max_intermediates == 0
    {
        return Err(MuscleError::LimitExceeded("procedure resource limit"));
    }
    if p.patterns
        .iter()
        .any(|x| x.template.len() > MAX_TEMPLATE_BYTES || !valid_template(&x.template, &p.inputs))
    {
        return Err(MuscleError::Invalid("procedure pattern"));
    }
    for (index, input) in p.inputs.iter().enumerate() {
        if input.name.is_empty()
            || p.inputs[..index].iter().any(|old| old.name == input.name)
            || input.min.is_some() && input.max.is_some() && input.min > input.max
        {
            return Err(MuscleError::Invalid("procedure input"));
        }
    }
    if p.output_variable >= p.intermediate_names.len()
        || p.response_template.len() > MAX_TEMPLATE_BYTES
    {
        return Err(MuscleError::Invalid("procedure output"));
    }
    for (index, name) in p.intermediate_names.iter().enumerate() {
        if name.is_empty() || p.intermediate_names[..index].iter().any(|old| old == name) {
            return Err(MuscleError::Invalid("procedure intermediate name"));
        }
    }
    let mut read = vec![false; p.intermediate_names.len()];
    for step in &p.steps {
        match *step {
            Step::ReadInput { input, variable } => {
                if input >= p.inputs.len()
                    || variable >= p.intermediate_names.len()
                    || read[variable]
                {
                    return Err(MuscleError::Invalid("procedure read step"));
                }
                read[variable] = true;
            }
            Step::Arithmetic {
                left,
                right,
                output,
                ..
            } => {
                validate_operand(left, p, &read)?;
                validate_operand(right, p, &read)?;
                if output >= p.intermediate_names.len() || read[output] {
                    return Err(MuscleError::Invalid("procedure arithmetic output"));
                }
                read[output] = true;
            }
            Step::Assert { left, right, .. } => {
                validate_operand(left, p, &read)?;
                validate_operand(right, p, &read)?;
            }
            Step::Compare {
                left,
                right,
                output,
                ..
            } => {
                validate_operand(left, p, &read)?;
                validate_operand(right, p, &read)?;
                if output >= p.intermediate_names.len() || read[output] {
                    return Err(MuscleError::Invalid("procedure comparison output"));
                }
                read[output] = true;
            }
            Step::Produce { variable } => {
                if variable >= p.intermediate_names.len()
                    || !read[variable]
                    || variable != p.output_variable
                {
                    return Err(MuscleError::Invalid("procedure produce step"));
                }
            }
        }
    }
    if !p
        .steps
        .iter()
        .any(|s| matches!(s, Step::Produce { variable } if *variable == p.output_variable))
    {
        return Err(MuscleError::Invalid("procedure has no output"));
    }
    Ok(())
}

pub use wire::{decode_procedure, encode_procedure};

fn validate_operand(operand: Operand, p: &Procedure, read: &[bool]) -> Result<(), MuscleError> {
    match operand {
        Operand::Input(i) if i >= p.inputs.len() => {
            Err(MuscleError::Invalid("procedure input reference"))
        }
        Operand::Variable(i) if i >= read.len() || !read[i] => {
            Err(MuscleError::Invalid("procedure variable reference"))
        }
        _ => Ok(()),
    }
}

fn value_for(
    operand: Operand,
    inputs: &[Option<Value>],
    vars: &[Option<Value>],
) -> Result<Value, MuscleError> {
    match operand {
        Operand::Input(i) => inputs
            .get(i)
            .and_then(|v| *v)
            .ok_or(MuscleError::MissingInput(format!("input-{i}"))),
        Operand::Variable(i) => vars
            .get(i)
            .and_then(|v| *v)
            .ok_or(MuscleError::Invalid("unassigned variable")),
        Operand::Literal(v) => Ok(v),
    }
}

pub fn execute(
    p: &Procedure,
    bindings: &Bindings,
    keep_trace: bool,
) -> Result<ExecutionResult, MuscleError> {
    validate_procedure(p)?;
    if !p.qualification.executable() {
        return Err(MuscleError::NotExecutable);
    }
    let mut inputs = vec![None; p.inputs.len()];
    for (name, value) in bindings {
        let index = p
            .inputs
            .iter()
            .position(|i| i.name == *name)
            .ok_or(MuscleError::Invalid("unknown input"))?;
        if !p.inputs[index].value_type.accepts(*value) {
            return Err(MuscleError::TypeMismatch);
        }
        if let Value::Number(n) = *value {
            if p.inputs[index]
                .min
                .is_some_and(|min| n.denominator != 1 || n.numerator < min)
                || p.inputs[index]
                    .max
                    .is_some_and(|max| n.denominator != 1 || n.numerator > max)
            {
                return Err(MuscleError::PreconditionFailed);
            }
        }
        if inputs[index].replace(*value).is_some() {
            return Err(MuscleError::Invalid("duplicate input"));
        }
    }
    if inputs
        .iter()
        .enumerate()
        .any(|(i, v)| v.is_none() && p.inputs[i].required)
    {
        return Err(MuscleError::MissingInput("required procedure input".into()));
    }
    let mut vars = vec![None; p.intermediate_names.len()];
    let mut trace = Vec::new();
    let mut produced = None;
    for (index, step) in p.steps.iter().enumerate() {
        if index >= p.resource_limits.max_steps as usize {
            return Err(MuscleError::LimitExceeded("procedure step limit"));
        }
        match *step {
            Step::ReadInput { input, variable } => vars[variable] = inputs[input],
            Step::Arithmetic {
                operation,
                left,
                right,
                output,
            } => {
                let value = compute_binary(
                    operation,
                    value_for(left, &inputs, &vars)?,
                    value_for(right, &inputs, &vars)?,
                )?;
                vars[output] = Some(value);
                if keep_trace {
                    trace.push(ExecutionStep {
                        index: index as u16,
                        operation: "arithmetic".into(),
                        result: Some(value),
                    });
                }
            }
            Step::Assert {
                left,
                operation,
                right,
            } => {
                let value = compute_binary(
                    operation.logic(),
                    value_for(left, &inputs, &vars)?,
                    value_for(right, &inputs, &vars)?,
                )?;
                if value != Value::Boolean(true) {
                    return Err(MuscleError::PreconditionFailed);
                }
                if keep_trace {
                    trace.push(ExecutionStep {
                        index: index as u16,
                        operation: "assert".into(),
                        result: Some(value),
                    });
                }
            }
            Step::Compare {
                left,
                operation,
                right,
                output,
            } => {
                let value = compute_binary(
                    operation.logic(),
                    value_for(left, &inputs, &vars)?,
                    value_for(right, &inputs, &vars)?,
                )?;
                vars[output] = Some(value);
                if keep_trace {
                    trace.push(ExecutionStep {
                        index: index as u16,
                        operation: "compare".into(),
                        result: Some(value),
                    });
                }
            }
            Step::Produce { variable } => {
                let value = vars[variable].ok_or(MuscleError::Invalid("unassigned output"))?;
                if !p.output_type.accepts(value) {
                    return Err(MuscleError::VerificationFailed);
                }
                produced = Some(value);
                if keep_trace {
                    trace.push(ExecutionStep {
                        index: index as u16,
                        operation: "produce".into(),
                        result: Some(value),
                    });
                }
            }
        }
        if trace.len() > p.resource_limits.max_trace as usize {
            return Err(MuscleError::LimitExceeded("procedure trace limit"));
        }
    }
    let value = produced.ok_or(MuscleError::VerificationFailed)?;
    Ok(ExecutionResult {
        procedure_id: p.id.clone(),
        procedure_version: p.version,
        value,
        response: render_response(&p.response_template, p, &inputs, value),
        trace,
    })
}

fn render_response(
    template: &str,
    p: &Procedure,
    inputs: &[Option<Value>],
    result: Value,
) -> String {
    let mut out = template.replace("{result}", &result.as_text());
    for (index, input) in p.inputs.iter().enumerate() {
        if let Some(value) = inputs[index] {
            out = out.replace(&format!("{{{}}}", input.name), &value.as_text());
        }
    }
    out
}

fn normalize(input: &str) -> String {
    let mut out = String::new();
    let mut space = false;
    for c in input.trim().trim_end_matches(['?', '!', '.']).chars() {
        if c.is_whitespace() {
            if !space {
                out.push(' ');
            }
            space = true;
        } else {
            out.push(c.to_ascii_lowercase());
            space = false;
        }
    }
    out
}

fn valid_template(template: &str, inputs: &[InputSpec]) -> bool {
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        let Some(close_rel) = rest[open + 1..].find('}') else {
            return false;
        };
        let close = open + 1 + close_rel;
        let name = &rest[open + 1..close];
        if inputs.iter().all(|i| i.name != name) {
            return false;
        }
        rest = &rest[close + 1..];
    }
    !template.contains("{{") && !template.contains("}}")
}

fn parse_value(text: &str, kind: ValueType) -> Option<Value> {
    match kind {
        ValueType::Boolean => match normalize(text).as_str() {
            "true" => Some(Value::Boolean(true)),
            "false" => Some(Value::Boolean(false)),
            _ => None,
        },
        ValueType::Number => {
            if let Some(number) = wiseowl_logic::number_word(text) {
                return Some(Value::Number(Rational::integer(number as i128)));
            }
            let digits = text.strip_prefix(['+', '-']).unwrap_or(text);
            if digits.is_empty() || !digits.bytes().all(|c| c.is_ascii_digit() || c == b'.') {
                return None;
            }
            wiseowl_logic::evaluate(&wiseowl_logic::ComputationRequest::expression(text))
                .ok()
                .map(|r| r.value)
                .filter(|v| matches!(v, Value::Number(_)))
        }
    }
}

fn match_pattern(pattern: &RequestPattern, inputs: &[InputSpec], source: &str) -> Option<Bindings> {
    let template = normalize(&pattern.template);
    let mut cursor = 0usize;
    let mut rest = template.as_str();
    let mut bindings = Vec::new();
    loop {
        let Some(open) = rest.find('{') else {
            if source.get(cursor..)? == rest {
                return Some(bindings);
            }
            return None;
        };
        let literal = &rest[..open];
        if !source.get(cursor..)?.starts_with(literal) {
            return None;
        }
        cursor += literal.len();
        let close_rel = rest[open + 1..].find('}')?;
        let close = open + 1 + close_rel;
        let name = &rest[open + 1..close];
        let next = &rest[close + 1..];
        let next_literal = next.split('{').next().unwrap_or("");
        let end = if next_literal.is_empty() {
            source.len()
        } else {
            source
                .get(cursor..)?
                .find(next_literal)
                .map(|p| cursor + p)?
        };
        let capture = source.get(cursor..end)?.trim();
        let spec = inputs.iter().find(|i| i.name == name)?;
        let value = parse_value(capture, spec.value_type)?;
        bindings.push((name.into(), value));
        cursor = end;
        rest = next;
    }
}

fn partial_missing_input(pattern: &RequestPattern, source: &str) -> Option<String> {
    let template = normalize(&pattern.template);
    let open = template.find('{')?;
    let prefix = &template[..open];
    if prefix.len() < 12 || !source.starts_with(prefix) {
        return None;
    }
    let name_end = template[open + 1..].find('}')?;
    let first_name = &template[open + 1..open + 1 + name_end];
    let after_first = &template[open + 1 + name_end + 1..];
    let next_open = after_first.find('{');
    let next_literal = next_open.map(|index| &after_first[..index]).unwrap_or("");
    let remainder = source[prefix.len()..].trim();
    if remainder.is_empty() {
        return Some(first_name.into());
    }
    if next_literal.is_empty() || !remainder.contains(next_literal) {
        return next_open.and_then(|index| {
            let end = after_first[index + 1..].find('}')?;
            Some(after_first[index + 1..index + 1 + end].into())
        });
    }
    let after_literal = remainder.split_once(next_literal)?.1.trim();
    if after_literal.is_empty() {
        next_open.and_then(|index| {
            let end = after_first[index + 1..].find('}')?;
            Some(after_first[index + 1..index + 1 + end].into())
        })
    } else {
        None
    }
}

fn reviewed_procedures() -> Vec<Procedure> {
    let limits = ResourceLimits::default();
    let mut out = Vec::new();
    out.push(number_procedure(
        "percentage-of",
        "Percentage of a value",
        "percentage",
        vec![
            "what is {percent}% of {base}",
            "calculate {percent} percent of {base}",
        ],
        vec!["percent", "base"],
        vec![
            Step::ReadInput {
                input: 0,
                variable: 0,
            },
            Step::ReadInput {
                input: 1,
                variable: 1,
            },
            Step::Arithmetic {
                operation: BinaryOp::Multiply,
                left: Operand::Variable(0),
                right: Operand::Variable(1),
                output: 2,
            },
            Step::Arithmetic {
                operation: BinaryOp::Divide,
                left: Operand::Variable(2),
                right: Operand::Literal(Value::Number(Rational::integer(100))),
                output: 3,
            },
            Step::Produce { variable: 3 },
        ],
        3,
        "{percent}% of {base} is {result}.",
    ));
    out.push(number_procedure(
        "percentage-increase",
        "Percentage increase",
        "percentage_change",
        vec![
            "increase {original} by {percent}%",
            "what is {original} increased by {percent}%",
        ],
        vec!["original", "percent"],
        vec![
            Step::ReadInput {
                input: 0,
                variable: 0,
            },
            Step::ReadInput {
                input: 1,
                variable: 1,
            },
            Step::Arithmetic {
                operation: BinaryOp::Multiply,
                left: Operand::Variable(0),
                right: Operand::Variable(1),
                output: 2,
            },
            Step::Arithmetic {
                operation: BinaryOp::Divide,
                left: Operand::Variable(2),
                right: Operand::Literal(Value::Number(Rational::integer(100))),
                output: 3,
            },
            Step::Arithmetic {
                operation: BinaryOp::Add,
                left: Operand::Variable(0),
                right: Operand::Variable(3),
                output: 4,
            },
            Step::Produce { variable: 4 },
        ],
        4,
        "Increasing {original} by {percent}% gives {result}.",
    ));
    out.push(number_procedure(
        "percentage-decrease",
        "Percentage decrease",
        "percentage_change",
        vec![
            "decrease {original} by {percent}%",
            "what is {original} decreased by {percent}%",
        ],
        vec!["original", "percent"],
        vec![
            Step::ReadInput {
                input: 0,
                variable: 0,
            },
            Step::ReadInput {
                input: 1,
                variable: 1,
            },
            Step::Arithmetic {
                operation: BinaryOp::Multiply,
                left: Operand::Variable(0),
                right: Operand::Variable(1),
                output: 2,
            },
            Step::Arithmetic {
                operation: BinaryOp::Divide,
                left: Operand::Variable(2),
                right: Operand::Literal(Value::Number(Rational::integer(100))),
                output: 3,
            },
            Step::Arithmetic {
                operation: BinaryOp::Subtract,
                left: Operand::Variable(0),
                right: Operand::Variable(3),
                output: 4,
            },
            Step::Produce { variable: 4 },
        ],
        4,
        "Decreasing {original} by {percent}% gives {result}.",
    ));
    out.push(number_procedure(
        "ratio",
        "Ratio of two values",
        "ratio",
        vec![
            "what is the ratio of {left} to {right}",
            "calculate the ratio of {left} to {right}",
        ],
        vec!["left", "right"],
        vec![
            Step::ReadInput {
                input: 0,
                variable: 0,
            },
            Step::ReadInput {
                input: 1,
                variable: 1,
            },
            Step::Assert {
                left: Operand::Variable(1),
                operation: ConditionOp::NotEqual,
                right: Operand::Literal(Value::Number(Rational::integer(0))),
            },
            Step::Arithmetic {
                operation: BinaryOp::Divide,
                left: Operand::Variable(0),
                right: Operand::Variable(1),
                output: 2,
            },
            Step::Produce { variable: 2 },
        ],
        2,
        "The ratio of {left} to {right} is {result}.",
    ));
    out.push(number_procedure(
        "rectangle-area",
        "Rectangle area",
        "geometry",
        vec!["calculate the area of a rectangle with length {length} and width {width}"],
        vec!["length", "width"],
        vec![
            Step::ReadInput {
                input: 0,
                variable: 0,
            },
            Step::ReadInput {
                input: 1,
                variable: 1,
            },
            Step::Assert {
                left: Operand::Variable(0),
                operation: ConditionOp::Greater,
                right: Operand::Literal(Value::Number(Rational::integer(0))),
            },
            Step::Assert {
                left: Operand::Variable(1),
                operation: ConditionOp::Greater,
                right: Operand::Literal(Value::Number(Rational::integer(0))),
            },
            Step::Arithmetic {
                operation: BinaryOp::Multiply,
                left: Operand::Variable(0),
                right: Operand::Variable(1),
                output: 2,
            },
            Step::Produce { variable: 2 },
        ],
        2,
        "The area is {result} square units.",
    ));
    out.push(number_procedure(
        "triangle-area",
        "Triangle area",
        "geometry",
        vec!["calculate the area of a triangle with base {base} and height {height}"],
        vec!["base", "height"],
        vec![
            Step::ReadInput {
                input: 0,
                variable: 0,
            },
            Step::ReadInput {
                input: 1,
                variable: 1,
            },
            Step::Assert {
                left: Operand::Variable(0),
                operation: ConditionOp::Greater,
                right: Operand::Literal(Value::Number(Rational::integer(0))),
            },
            Step::Assert {
                left: Operand::Variable(1),
                operation: ConditionOp::Greater,
                right: Operand::Literal(Value::Number(Rational::integer(0))),
            },
            Step::Arithmetic {
                operation: BinaryOp::Multiply,
                left: Operand::Variable(0),
                right: Operand::Variable(1),
                output: 2,
            },
            Step::Arithmetic {
                operation: BinaryOp::Divide,
                left: Operand::Variable(2),
                right: Operand::Literal(Value::Number(Rational::integer(2))),
                output: 3,
            },
            Step::Produce { variable: 3 },
        ],
        3,
        "The area is {result} square units.",
    ));
    out.push(boolean_procedure(
        "greater-than",
        "Greater-than decision",
        "boolean_decision",
        "is {left} greater than {right}",
        ConditionOp::Greater,
    ));
    for p in &mut out {
        p.resource_limits = limits.clone();
    }
    out
}

fn number_procedure(
    id: &str,
    name: &str,
    intent: &str,
    patterns: Vec<&str>,
    inputs: Vec<&str>,
    steps: Vec<Step>,
    output: usize,
    response: &str,
) -> Procedure {
    let intermediate_names = (0..=output).map(|i| format!("v{i}")).collect();
    Procedure {
        id: id.into(),
        name: name.into(),
        version: 1,
        supported_intent: intent.into(),
        patterns: patterns.into_iter().map(RequestPattern::new).collect(),
        inputs: inputs.into_iter().map(InputSpec::number).collect(),
        domain: "deterministic arithmetic".into(),
        preconditions: Vec::new(),
        steps,
        required_capabilities: vec!["logic.arithmetic".into()],
        intermediate_names,
        output_type: ValueType::Number,
        output_variable: output,
        postconditions: vec!["output is a finite exact rational".into()],
        verification_rules: vec!["re-execute typed steps and verify output type".into()],
        resource_limits: ResourceLimits::default(),
        provenance: "OWL-MUSCLE-01 reviewed built-in library".into(),
        qualification: QualificationStatus::Enabled,
        response_template: response.into(),
    }
}

fn boolean_procedure(
    id: &str,
    name: &str,
    intent: &str,
    pattern: &str,
    operation: ConditionOp,
) -> Procedure {
    Procedure {
        id: id.into(),
        name: name.into(),
        version: 1,
        supported_intent: intent.into(),
        patterns: vec![RequestPattern::new(pattern)],
        inputs: vec![InputSpec::number("left"), InputSpec::number("right")],
        domain: "deterministic Boolean comparison".into(),
        preconditions: Vec::new(),
        steps: vec![
            Step::ReadInput {
                input: 0,
                variable: 0,
            },
            Step::ReadInput {
                input: 1,
                variable: 1,
            },
            Step::Compare {
                left: Operand::Variable(0),
                operation,
                right: Operand::Variable(1),
                output: 2,
            },
            Step::Produce { variable: 2 },
        ],
        required_capabilities: vec!["logic.comparison".into()],
        intermediate_names: vec!["left".into(), "right".into(), "decision".into()],
        output_type: ValueType::Boolean,
        output_variable: 2,
        postconditions: vec!["output is Boolean".into()],
        verification_rules: vec!["comparison is evaluated by Logic Engine".into()],
        resource_limits: ResourceLimits::default(),
        provenance: "OWL-MUSCLE-01 reviewed built-in library".into(),
        qualification: QualificationStatus::Enabled,
        response_template: "{result}".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reviewed_procedures_compute_unseen_values() {
        let registry = ProcedureRegistry::reviewed();
        let result = registry
            .execute_text("What is 17% of 360?", true)
            .unwrap()
            .unwrap();
        assert_eq!(result.value.as_text(), "61.2");
        assert_eq!(result.procedure_id, "percentage-of");
        let triangle = registry
            .execute_text(
                "Calculate the area of a triangle with base 12 and height 8",
                false,
            )
            .unwrap()
            .unwrap();
        assert_eq!(triangle.value.as_text(), "48");
    }

    #[test]
    fn explanations_do_not_take_fast_path() {
        let registry = ProcedureRegistry::reviewed();
        assert!(matches!(
            registry.discover("What is the formula for triangle area?"),
            Discovery::NoMatch
        ));
        assert!(matches!(
            registry.discover("Explain why percentage increase differs from decrease"),
            Discovery::NoMatch
        ));
    }

    #[test]
    fn invalid_definition_and_missing_input_are_rejected() {
        let registry = ProcedureRegistry::reviewed();
        assert!(matches!(
            registry.execute_text("Calculate the area of a triangle with base 12", false),
            Err(MuscleError::MissingInput(_))
        ));
        let mut candidate = reviewed_procedures().remove(0);
        candidate.qualification = QualificationStatus::Candidate;
        assert!(!candidate.qualification.executable());
        assert!(validate_procedure(&candidate).is_ok());
    }
}
