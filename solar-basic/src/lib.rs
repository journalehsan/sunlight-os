#![forbid(unsafe_code)]

mod expression;
mod handlers;
mod source;
mod vm;

#[cfg(test)]
mod tests;

pub use handlers::{parse_handlers, Handler, Handlers, LabelHost};
pub use source::{Diagnostic, ErrorKind, Span};
use std::io::Write;

#[derive(Debug)]
pub struct Program(Vec<Print>);

#[derive(Debug)]
struct Print {
    span: Span,
    expression: expression::Expr,
}

/// Parses an entire BASIC file before any statements execute.
pub fn parse(source: &str) -> Result<Program, Diagnostic> {
    let mut statements = Vec::new();
    for (body, span) in source::statement_lines(source) {
        let start = span.start;
        let end = body.find([' ', '\t']).unwrap_or(body.len());
        let (keyword, operand) = body.split_at(end);
        if !keyword.eq_ignore_ascii_case("PRINT") {
            return Err(Diagnostic::new(
                ErrorKind::Syntax,
                Span::new(start, start + end),
                "Expected PRINT.",
            ));
        }
        statements.push(Print {
            span,
            expression: expression::parse(operand, start + end)?,
        });
    }
    Ok(Program(statements))
}

impl Program {
    /// Source spans in the order in which the statements execute.
    pub fn statement_spans(&self) -> impl Iterator<Item = Span> + '_ {
        self.0.iter().map(|statement| statement.span)
    }

    /// Executes the parsed program using an output stream supplied by the caller.
    pub fn run(&self, output: impl Write) -> Result<(), Diagnostic> {
        vm::run(self, output)
    }

    #[cfg(test)]
    fn run_reference(&self, mut output: impl Write) -> Result<(), Diagnostic> {
        for statement in &self.0 {
            let value = statement.expression.evaluate()?;
            writeln!(output, "{value}").map_err(|error| {
                Diagnostic::new(ErrorKind::Output, statement.span, error.to_string())
            })?;
        }
        Ok(())
    }
}
