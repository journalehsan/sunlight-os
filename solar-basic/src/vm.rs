use crate::expression::{Expr, Node, Token, Value};
use crate::{Diagnostic, ErrorKind, Handler, LabelHost, Program, Span};
use std::io::Write;

enum Instruction {
    Push(i64),
    RequireInteger(Span),
    Negate(Span),
    Binary(Token, Span),
    Print(Span),
    SetLabel,
}

enum Effect {
    Print(Span, Value),
    SetLabel(Value),
}

pub(super) fn run(program: &Program, mut output: impl Write) -> Result<(), Diagnostic> {
    let mut code = Vec::new();
    for statement in &program.0 {
        lower(&statement.expression, &mut code);
        code.push(Instruction::Print(statement.span));
    }

    execute(code, |effect| match effect {
        Effect::Print(span, value) => writeln!(output, "{value}")
            .map_err(|error| Diagnostic::new(ErrorKind::Output, span, error.to_string())),
        Effect::SetLabel(_) => unreachable!("PRINT program has no label instructions"),
    })
}

pub(super) fn run_handler(handler: &Handler, host: &mut impl LabelHost) -> Result<(), Diagnostic> {
    let mut code = Vec::new();
    lower(&handler.expression, &mut code);
    code.push(Instruction::SetLabel);
    execute(code, |effect| match effect {
        Effect::SetLabel(value) => host
            .set_label_text(&handler.widget_id, &value.to_string())
            .map_err(|message| Diagnostic::new(ErrorKind::Runtime, handler.widget_span, message)),
        Effect::Print(..) => unreachable!("label handler has no PRINT instructions"),
    })
}

fn execute(
    code: Vec<Instruction>,
    mut emit: impl FnMut(Effect) -> Result<(), Diagnostic>,
) -> Result<(), Diagnostic> {
    let mut stack = Vec::new();
    for instruction in code {
        match instruction {
            Instruction::Push(number) => stack.push(Value::Number(number)),
            Instruction::RequireInteger(span) => {
                if matches!(stack.last(), Some(Value::Bool(_))) {
                    return Err(runtime(span, "Expected Integer, got Boolean."));
                }
            }
            Instruction::Negate(span) => {
                let number = pop_integer(&mut stack)
                    .checked_neg()
                    .ok_or_else(|| runtime(span, "Integer overflow in unary '-'."))?;
                stack.push(Value::Number(number));
            }
            Instruction::Binary(operator, span) => {
                let right = pop_integer(&mut stack);
                let left = pop_integer(&mut stack);
                stack.push(binary(operator, span, left, right)?);
            }
            Instruction::Print(span) => {
                let value = stack.pop().expect("PRINT requires a value");
                emit(Effect::Print(span, value))?;
            }
            Instruction::SetLabel => {
                let value = stack.pop().expect("SETLABEL requires a value");
                emit(Effect::SetLabel(value))?;
            }
        }
    }
    debug_assert!(stack.is_empty());
    Ok(())
}

fn lower(expression: &Expr, code: &mut Vec<Instruction>) {
    match &expression.node {
        Node::Number(number) => code.push(Instruction::Push(*number)),
        Node::Unary(operator, span, operand) => {
            lower_integer(operand, code);
            match operator {
                Token::Minus => code.push(Instruction::Negate(*span)),
                Token::Plus => {}
                _ => unreachable!("expected a unary operator"),
            }
        }
        Node::Binary(operator, span, left, right) => {
            lower_integer(left, code);
            lower_integer(right, code);
            code.push(Instruction::Binary(*operator, *span));
        }
    }
}

fn lower_integer(expression: &Expr, code: &mut Vec<Instruction>) {
    lower(expression, code);
    code.push(Instruction::RequireInteger(expression.span));
}

fn pop_integer(stack: &mut Vec<Value>) -> i64 {
    match stack.pop() {
        Some(Value::Number(number)) => number,
        _ => unreachable!("arithmetic operands must pass RequireInteger"),
    }
}

fn runtime(span: Span, message: &str) -> Diagnostic {
    Diagnostic::new(ErrorKind::Runtime, span, message)
}

fn binary(operator: Token, span: Span, left: i64, right: i64) -> Result<Value, Diagnostic> {
    use Token::*;
    use Value::{Bool, Number};

    Ok(match operator {
        Plus => Number(left.saturating_add(right)),
        Minus => Number(left.saturating_sub(right)),
        Multiply => Number(left.saturating_mul(right)),
        Divide if right == 0 => return Err(runtime(span, "Division by zero error.")),
        Divide => Number(left.saturating_div(right)),
        Modulo if right == 0 => return Err(runtime(span, "Modulo by zero error.")),
        Modulo => Number(if right == -1 { 0 } else { left % right }),
        Equals => Bool(left == right),
        NotEquals => Bool(left != right),
        LessThan => Bool(left < right),
        GreaterThan => Bool(left > right),
        LessOrEqual => Bool(left <= right),
        GreaterOrEqual => Bool(left >= right),
        _ => unreachable!("expected a binary operator"),
    })
}
