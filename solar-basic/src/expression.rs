use crate::{Diagnostic, ErrorKind, Span};

const MAX_TOKENS: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Token {
    Number(i64),
    Plus,
    Minus,
    Multiply,
    Divide,
    Modulo,
    Equals,
    NotEquals,
    LessThan,
    GreaterThan,
    LessOrEqual,
    GreaterOrEqual,
    LParen,
    RParen,
}

#[derive(Debug)]
pub(crate) struct Expr {
    pub(crate) span: Span,
    pub(crate) node: Node,
}

#[derive(Debug)]
pub(crate) enum Node {
    Number(i64),
    Unary(Token, Span, Box<Expr>),
    Binary(Token, Span, Box<Expr>, Box<Expr>),
}

pub(crate) enum Value {
    Number(i64),
    Bool(bool),
}

impl std::fmt::Display for Value {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Number(number) => write!(formatter, "{number}"),
            Self::Bool(value) => formatter.write_str(if *value { "True" } else { "False" }),
        }
    }
}

fn syntax(span: Span, message: impl Into<String>) -> Diagnostic {
    Diagnostic::new(ErrorKind::Syntax, span, message)
}

fn tokenize_math(input: &str, offset: usize) -> Result<Vec<(Token, Span)>, Diagnostic> {
    let mut tokens = Vec::new();
    let mut chars = input.char_indices().peekable();
    while let Some((start, character)) = chars.next() {
        let initial = Span::new(offset + start, offset + start + character.len_utf8());
        let token = match character {
            ' ' | '\t' | '\r' => continue,
            '+' => Token::Plus,
            '-' => Token::Minus,
            '*' => Token::Multiply,
            '/' => Token::Divide,
            '%' => Token::Modulo,
            '(' => Token::LParen,
            ')' => Token::RParen,
            '=' | '!' | '<' | '>' => match (character, chars.next_if(|&(_, next)| next == '=')) {
                ('=', Some(_)) => Token::Equals,
                ('!', Some(_)) => Token::NotEquals,
                ('<', Some(_)) => Token::LessOrEqual,
                ('>', Some(_)) => Token::GreaterOrEqual,
                ('<', None) => Token::LessThan,
                ('>', None) => Token::GreaterThan,
                ('=', None) => {
                    return Err(syntax(
                        initial,
                        "Single '=' not allowed in math. Use '==' for comparison.",
                    ));
                }
                ('!', None) => {
                    return Err(syntax(initial, "Unexpected '!'. Use '!=' for not-equal."))
                }
                _ => unreachable!(),
            },
            '0'..='9' => {
                let mut number = i64::from(character as u8 - b'0');
                while let Some((_, digit)) = chars.next_if(|&(_, next)| next.is_ascii_digit()) {
                    number = number
                        .saturating_mul(10)
                        .saturating_add(i64::from(digit as u8 - b'0'));
                }
                Token::Number(number)
            }
            _ => {
                return Err(syntax(
                    initial,
                    format!("Invalid character in math expression: '{character}'"),
                ))
            }
        };
        let end = chars.peek().map_or(input.len(), |&(index, _)| index);
        let span = Span::new(offset + start, offset + end);
        if tokens.len() == MAX_TOKENS {
            return Err(syntax(span, "Expression exceeds 64 tokens."));
        }
        tokens.push((token, span));
    }
    Ok(tokens)
}

pub(crate) fn parse(input: &str, offset: usize) -> Result<Expr, Diagnostic> {
    let end = offset + input.len();
    let mut parser = Parser {
        tokens: tokenize_math(input, offset)?.into_iter().peekable(),
        end: Span::new(end, end),
    };
    let expression = parser.parse_expression()?;
    if let Some((_, span)) = parser.tokens.next() {
        return Err(syntax(span, "Unexpected token after expression."));
    }
    Ok(expression)
}

struct Parser {
    tokens: std::iter::Peekable<std::vec::IntoIter<(Token, Span)>>,
    end: Span,
}

impl Parser {
    fn parse_expression(&mut self) -> Result<Expr, Diagnostic> {
        let left = self.parse_additive()?;
        if let Some(&(
            operator @ (Token::Equals
            | Token::NotEquals
            | Token::LessThan
            | Token::GreaterThan
            | Token::LessOrEqual
            | Token::GreaterOrEqual),
            span,
        )) = self.tokens.peek()
        {
            self.tokens.next();
            Ok(Expr::binary(operator, span, left, self.parse_additive()?))
        } else {
            Ok(left)
        }
    }

    fn parse_additive(&mut self) -> Result<Expr, Diagnostic> {
        let mut left = self.parse_multiplicative()?;
        while let Some(&(operator @ (Token::Plus | Token::Minus), span)) = self.tokens.peek() {
            self.tokens.next();
            left = Expr::binary(operator, span, left, self.parse_multiplicative()?);
        }
        Ok(left)
    }

    fn parse_multiplicative(&mut self) -> Result<Expr, Diagnostic> {
        let mut left = self.parse_primary()?;
        while let Some(&(operator @ (Token::Multiply | Token::Divide | Token::Modulo), span)) =
            self.tokens.peek()
        {
            self.tokens.next();
            left = Expr::binary(operator, span, left, self.parse_primary()?);
        }
        Ok(left)
    }

    fn parse_primary(&mut self) -> Result<Expr, Diagnostic> {
        match self.tokens.next() {
            Some((Token::Number(number), span)) => Ok(Expr {
                span,
                node: Node::Number(number),
            }),
            Some((Token::LParen, open)) => {
                let mut inner = self.parse_expression()?;
                match self.tokens.next() {
                    Some((Token::RParen, close)) => {
                        inner.span = Span::new(open.start, close.end);
                        Ok(inner)
                    }
                    next => Err(syntax(
                        next.map_or(self.end, |(_, span)| span),
                        "Missing closing parenthesis ')'.",
                    )),
                }
            }
            Some((operator @ (Token::Plus | Token::Minus), span)) => {
                let operand = self.parse_primary()?;
                Ok(Expr {
                    span: Span::new(span.start, operand.span.end),
                    node: Node::Unary(operator, span, Box::new(operand)),
                })
            }
            next => Err(syntax(
                next.map_or(self.end, |(_, span)| span),
                "Expected a number or '('.",
            )),
        }
    }
}

impl Expr {
    fn binary(operator: Token, span: Span, left: Self, right: Self) -> Self {
        Self {
            span: Span::new(left.span.start, right.span.end),
            node: Node::Binary(operator, span, Box::new(left), Box::new(right)),
        }
    }

    #[cfg(test)]
    fn integer(&self) -> Result<i64, Diagnostic> {
        match self.evaluate()? {
            Value::Number(number) => Ok(number),
            Value::Bool(_) => Err(Diagnostic::new(
                ErrorKind::Runtime,
                self.span,
                "Expected Integer, got Boolean.",
            )),
        }
    }

    #[cfg(test)]
    pub(crate) fn evaluate(&self) -> Result<Value, Diagnostic> {
        use Token::*;
        use Value::{Bool, Number as Integer};

        match &self.node {
            Node::Number(number) => Ok(Integer(*number)),
            Node::Unary(operator, span, operand) => {
                let number = operand.integer()?;
                if *operator == Minus {
                    number.checked_neg().map(Integer).ok_or_else(|| {
                        Diagnostic::new(ErrorKind::Runtime, *span, "Integer overflow in unary '-'.")
                    })
                } else {
                    Ok(Integer(number))
                }
            }
            Node::Binary(operator, span, left, right) => {
                let left = left.integer()?;
                let right = right.integer()?;
                let zero_error = |message| Diagnostic::new(ErrorKind::Runtime, *span, message);
                Ok(match operator {
                    Plus => Integer(left.saturating_add(right)),
                    Minus => Integer(left.saturating_sub(right)),
                    Multiply => Integer(left.saturating_mul(right)),
                    Divide if right == 0 => return Err(zero_error("Division by zero error.")),
                    Divide => Integer(left.saturating_div(right)),
                    Modulo if right == 0 => return Err(zero_error("Modulo by zero error.")),
                    Modulo => Integer(if right == -1 { 0 } else { left % right }),
                    Equals => Bool(left == right),
                    NotEquals => Bool(left != right),
                    LessThan => Bool(left < right),
                    GreaterThan => Bool(left > right),
                    LessOrEqual => Bool(left <= right),
                    GreaterOrEqual => Bool(left >= right),
                    _ => unreachable!(),
                })
            }
        }
    }
}
