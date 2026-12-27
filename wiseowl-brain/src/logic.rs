use alloc::string::String;
use wiseowl_logic::{ComputationResult, Error, Rational, Value};

pub use wiseowl_logic::{compute_binary, recognize_request, BinaryOp, ComputationRequest};

pub fn render(result: &ComputationResult) -> String {
    format_value(result.value)
}

pub fn format_value(value: Value) -> String {
    value.as_text()
}

pub fn add_to_previous(previous: Value, operand: Rational) -> Result<Value, Error> {
    wiseowl_logic::compute_binary(BinaryOp::Add, previous, Value::Number(operand))
}
