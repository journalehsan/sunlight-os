use alloc::{string::String, vec::Vec};

use wiseowl_logic::{BinaryOp, Rational, Value};

use crate::{
    ConditionOp, InputSpec, MuscleError, Operand, Procedure, QualificationStatus, RequestPattern,
    ResourceLimits, Step, ValueType, PROCEDURE_SCHEMA_VERSION,
};

const MAGIC: u32 = 0x4F57_5052; // OWPR

struct Writer {
    bytes: Vec<u8>,
}
impl Writer {
    fn new() -> Self {
        Self { bytes: Vec::new() }
    }
    fn u8(&mut self, value: u8) {
        self.bytes.push(value);
    }
    fn u16(&mut self, value: u16) {
        self.bytes.extend_from_slice(&value.to_le_bytes());
    }
    fn u32(&mut self, value: u32) {
        self.bytes.extend_from_slice(&value.to_le_bytes());
    }
    fn i128(&mut self, value: i128) {
        self.bytes.extend_from_slice(&value.to_le_bytes());
    }
    fn string(&mut self, value: &str) -> Result<(), MuscleError> {
        if value.len() > u16::MAX as usize {
            return Err(MuscleError::Invalid("procedure string too long"));
        }
        self.u16(value.len() as u16);
        self.bytes.extend_from_slice(value.as_bytes());
        Ok(())
    }
    fn strings(&mut self, values: &[String]) -> Result<(), MuscleError> {
        if values.len() > u16::MAX as usize {
            return Err(MuscleError::Invalid("procedure list too long"));
        }
        self.u16(values.len() as u16);
        for value in values {
            self.string(value)?;
        }
        Ok(())
    }
}

struct Reader<'a> {
    bytes: &'a [u8],
    pos: usize,
}
impl<'a> Reader<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, pos: 0 }
    }
    fn take(&mut self, n: usize) -> Result<&'a [u8], MuscleError> {
        let end = self
            .pos
            .checked_add(n)
            .ok_or(MuscleError::Invalid("procedure payload"))?;
        let out = self
            .bytes
            .get(self.pos..end)
            .ok_or(MuscleError::Invalid("truncated procedure"))?;
        self.pos = end;
        Ok(out)
    }
    fn u8(&mut self) -> Result<u8, MuscleError> {
        Ok(self.take(1)?[0])
    }
    fn u16(&mut self) -> Result<u16, MuscleError> {
        Ok(u16::from_le_bytes(self.take(2)?.try_into().unwrap()))
    }
    fn u32(&mut self) -> Result<u32, MuscleError> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn i128(&mut self) -> Result<i128, MuscleError> {
        Ok(i128::from_le_bytes(self.take(16)?.try_into().unwrap()))
    }
    fn string(&mut self) -> Result<String, MuscleError> {
        let len = self.u16()? as usize;
        let bytes = self.take(len)?;
        Ok(core::str::from_utf8(bytes)
            .map_err(|_| MuscleError::Invalid("procedure string utf8"))?
            .into())
    }
    fn strings(&mut self) -> Result<Vec<String>, MuscleError> {
        let n = self.u16()? as usize;
        if n > 64 {
            return Err(MuscleError::LimitExceeded("procedure list"));
        }
        let mut out = Vec::with_capacity(n);
        for _ in 0..n {
            out.push(self.string()?);
        }
        Ok(out)
    }
}

pub fn encode_procedure(p: &Procedure) -> Result<Vec<u8>, MuscleError> {
    crate::validate_procedure(p)?;
    let mut w = Writer::new();
    w.u32(MAGIC);
    w.u16(PROCEDURE_SCHEMA_VERSION);
    w.string(&p.id)?;
    w.string(&p.name)?;
    w.u16(p.version);
    w.string(&p.supported_intent)?;
    if p.patterns.len() > u16::MAX as usize {
        return Err(MuscleError::Invalid("pattern count"));
    }
    w.u16(p.patterns.len() as u16);
    for pattern in &p.patterns {
        w.string(&pattern.template)?;
    }
    if p.inputs.len() > u16::MAX as usize {
        return Err(MuscleError::Invalid("input count"));
    }
    w.u16(p.inputs.len() as u16);
    for input in &p.inputs {
        w.string(&input.name)?;
        w.u8(input.value_type.tag());
        w.u8(input.required as u8);
        opt_i128(&mut w, input.min);
        opt_i128(&mut w, input.max);
    }
    w.string(&p.domain)?;
    w.strings(&p.preconditions)?;
    if p.steps.len() > u16::MAX as usize {
        return Err(MuscleError::Invalid("step count"));
    }
    w.u16(p.steps.len() as u16);
    for step in &p.steps {
        encode_step(&mut w, step);
    }
    w.strings(&p.required_capabilities)?;
    w.strings(&p.intermediate_names)?;
    w.u8(p.output_type.tag());
    w.u16(p.output_variable as u16);
    w.strings(&p.postconditions)?;
    w.strings(&p.verification_rules)?;
    w.u16(p.resource_limits.max_steps);
    w.u16(p.resource_limits.max_intermediates);
    w.u16(p.resource_limits.max_trace);
    w.string(&p.provenance)?;
    w.u8(p.qualification.tag());
    w.string(&p.response_template)?;
    Ok(w.bytes)
}

pub fn decode_procedure(bytes: &[u8]) -> Result<Procedure, MuscleError> {
    let mut r = Reader::new(bytes);
    if r.u32()? != MAGIC || r.u16()? != PROCEDURE_SCHEMA_VERSION {
        return Err(MuscleError::Invalid("procedure schema"));
    }
    let id = r.string()?;
    let name = r.string()?;
    let version = r.u16()?;
    let supported_intent = r.string()?;
    let pattern_count = r.u16()? as usize;
    if pattern_count > 16 {
        return Err(MuscleError::LimitExceeded("patterns"));
    }
    let mut patterns = Vec::with_capacity(pattern_count);
    for _ in 0..pattern_count {
        patterns.push(RequestPattern {
            template: r.string()?,
        });
    }
    let input_count = r.u16()? as usize;
    if input_count > crate::MAX_INPUTS {
        return Err(MuscleError::LimitExceeded("inputs"));
    }
    let mut inputs = Vec::with_capacity(input_count);
    for _ in 0..input_count {
        inputs.push(InputSpec {
            name: r.string()?,
            value_type: ValueType::from_tag(r.u8()?).ok_or(MuscleError::Invalid("input type"))?,
            required: r.u8()? != 0,
            min: read_i128(&mut r)?,
            max: read_i128(&mut r)?,
        });
    }
    let domain = r.string()?;
    let preconditions = r.strings()?;
    let step_count = r.u16()? as usize;
    if step_count > crate::MAX_STEPS {
        return Err(MuscleError::LimitExceeded("steps"));
    }
    let mut steps = Vec::with_capacity(step_count);
    for _ in 0..step_count {
        steps.push(decode_step(&mut r)?);
    }
    let required_capabilities = r.strings()?;
    let intermediate_names = r.strings()?;
    let output_type = ValueType::from_tag(r.u8()?).ok_or(MuscleError::Invalid("output type"))?;
    let output_variable = r.u16()? as usize;
    let postconditions = r.strings()?;
    let verification_rules = r.strings()?;
    let resource_limits = ResourceLimits {
        max_steps: r.u16()?,
        max_intermediates: r.u16()?,
        max_trace: r.u16()?,
    };
    let provenance = r.string()?;
    let qualification =
        QualificationStatus::from_tag(r.u8()?).ok_or(MuscleError::Invalid("qualification"))?;
    let response_template = r.string()?;
    let p = Procedure {
        id,
        name,
        version,
        supported_intent,
        patterns,
        inputs,
        domain,
        preconditions,
        steps,
        required_capabilities,
        intermediate_names,
        output_type,
        output_variable,
        postconditions,
        verification_rules,
        resource_limits,
        provenance,
        qualification,
        response_template,
    };
    crate::validate_procedure(&p)?;
    if r.pos != bytes.len() {
        return Err(MuscleError::Invalid("trailing procedure payload"));
    }

    Ok(p)
}

fn opt_i128(w: &mut Writer, value: Option<i128>) {
    match value {
        Some(value) => {
            w.u8(1);
            w.i128(value);
        }
        None => w.u8(0),
    }
}
fn read_i128(r: &mut Reader<'_>) -> Result<Option<i128>, MuscleError> {
    Ok(match r.u8()? {
        0 => None,
        1 => Some(r.i128()?),
        _ => return Err(MuscleError::Invalid("optional integer")),
    })
}

fn encode_value(w: &mut Writer, value: Value) {
    match value {
        Value::Number(n) => {
            w.u8(1);
            w.i128(n.numerator);
            w.i128(n.denominator);
        }
        Value::Boolean(b) => {
            w.u8(2);
            w.u8(b as u8);
        }
    }
}
fn decode_value(r: &mut Reader<'_>) -> Result<Value, MuscleError> {
    match r.u8()? {
        1 => Ok(Value::Number(
            Rational::new(r.i128()?, r.i128()?).map_err(MuscleError::Logic)?,
        )),
        2 => Ok(Value::Boolean(r.u8()? != 0)),
        _ => Err(MuscleError::Invalid("value type")),
    }
}
fn encode_operand(w: &mut Writer, operand: Operand) {
    match operand {
        Operand::Input(i) => {
            w.u8(1);
            w.u16(i as u16);
        }
        Operand::Variable(i) => {
            w.u8(2);
            w.u16(i as u16);
        }
        Operand::Literal(v) => {
            w.u8(3);
            encode_value(w, v);
        }
    }
}
fn decode_operand(r: &mut Reader<'_>) -> Result<Operand, MuscleError> {
    match r.u8()? {
        1 => Ok(Operand::Input(r.u16()? as usize)),
        2 => Ok(Operand::Variable(r.u16()? as usize)),
        3 => Ok(Operand::Literal(decode_value(r)?)),
        _ => Err(MuscleError::Invalid("operand type")),
    }
}
fn op_tag(op: BinaryOp) -> u8 {
    match op {
        BinaryOp::Add => 1,
        BinaryOp::Subtract => 2,
        BinaryOp::Multiply => 3,
        BinaryOp::Divide => 4,
        BinaryOp::Modulo => 5,
        BinaryOp::Power => 6,
        BinaryOp::Equal => 7,
        BinaryOp::NotEqual => 8,
        BinaryOp::Less => 9,
        BinaryOp::LessEqual => 10,
        BinaryOp::Greater => 11,
        BinaryOp::GreaterEqual => 12,
        BinaryOp::And => 13,
        BinaryOp::Or => 14,
        BinaryOp::Xor => 15,
    }
}
fn op_from_tag(tag: u8) -> Option<BinaryOp> {
    Some(match tag {
        1 => BinaryOp::Add,
        2 => BinaryOp::Subtract,
        3 => BinaryOp::Multiply,
        4 => BinaryOp::Divide,
        5 => BinaryOp::Modulo,
        6 => BinaryOp::Power,
        7 => BinaryOp::Equal,
        8 => BinaryOp::NotEqual,
        9 => BinaryOp::Less,
        10 => BinaryOp::LessEqual,
        11 => BinaryOp::Greater,
        12 => BinaryOp::GreaterEqual,
        13 => BinaryOp::And,
        14 => BinaryOp::Or,
        15 => BinaryOp::Xor,
        _ => return None,
    })
}
fn encode_step(w: &mut Writer, step: &Step) {
    match *step {
        Step::ReadInput { input, variable } => {
            w.u8(1);
            w.u16(input as u16);
            w.u16(variable as u16);
        }
        Step::Arithmetic {
            operation,
            left,
            right,
            output,
        } => {
            w.u8(2);
            w.u8(op_tag(operation));
            encode_operand(w, left);
            encode_operand(w, right);
            w.u16(output as u16);
        }
        Step::Assert {
            left,
            operation,
            right,
        } => {
            w.u8(3);
            encode_operand(w, left);
            w.u8(operation.tag());
            encode_operand(w, right);
        }
        Step::Compare {
            left,
            operation,
            right,
            output,
        } => {
            w.u8(4);
            encode_operand(w, left);
            w.u8(operation.tag());
            encode_operand(w, right);
            w.u16(output as u16);
        }
        Step::Produce { variable } => {
            w.u8(5);
            w.u16(variable as u16);
        }
    }
}
fn decode_step(r: &mut Reader<'_>) -> Result<Step, MuscleError> {
    match r.u8()? {
        1 => Ok(Step::ReadInput {
            input: r.u16()? as usize,
            variable: r.u16()? as usize,
        }),
        2 => Ok(Step::Arithmetic {
            operation: op_from_tag(r.u8()?).ok_or(MuscleError::Invalid("operation type"))?,
            left: decode_operand(r)?,
            right: decode_operand(r)?,
            output: r.u16()? as usize,
        }),
        3 => Ok(Step::Assert {
            left: decode_operand(r)?,
            operation: ConditionOp::from_tag(r.u8()?)
                .ok_or(MuscleError::Invalid("condition type"))?,
            right: decode_operand(r)?,
        }),
        4 => Ok(Step::Compare {
            left: decode_operand(r)?,
            operation: ConditionOp::from_tag(r.u8()?)
                .ok_or(MuscleError::Invalid("condition type"))?,
            right: decode_operand(r)?,
            output: r.u16()? as usize,
        }),
        5 => Ok(Step::Produce {
            variable: r.u16()? as usize,
        }),
        _ => Err(MuscleError::Invalid("unknown procedure operation")),
    }
}
