#![no_std]

extern crate alloc;

use alloc::{
    boxed::Box,
    format,
    string::{String, ToString},
    vec::Vec,
};
use core::fmt;

pub const ENGINE_VERSION: &str = "owl-logic-01.v1";
pub const MAX_INPUT_BYTES: usize = 512;
pub const MAX_NODES: usize = 128;
pub const MAX_DEPTH: usize = 32;
pub const MAX_LITERAL_DIGITS: usize = 38;
pub const MAX_EXPONENT: u32 = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rational {
    pub numerator: i128,
    pub denominator: i128,
}

impl Rational {
    pub const fn integer(value: i128) -> Self {
        Self {
            numerator: value,
            denominator: 1,
        }
    }
    pub fn new(numerator: i128, denominator: i128) -> Result<Self, Error> {
        if denominator == 0 {
            return Err(Error::DivisionByZero);
        }
        let sign = if denominator < 0 { -1 } else { 1 };
        let numerator = numerator.checked_mul(sign).ok_or(Error::Overflow)?;
        let denominator = denominator.abs();
        let gcd = gcd(numerator.unsigned_abs(), denominator as u128) as i128;
        Ok(Self {
            numerator: numerator / gcd,
            denominator: denominator / gcd,
        })
    }
    pub fn add(self, other: Self) -> Result<Self, Error> {
        self.combine(other, |a, b| a.checked_add(b), |a, b| a.checked_mul(b))
    }
    pub fn sub(self, other: Self) -> Result<Self, Error> {
        self.combine(other, |a, b| a.checked_sub(b), |a, b| a.checked_mul(b))
    }
    pub fn mul(self, other: Self) -> Result<Self, Error> {
        let n = self
            .numerator
            .checked_mul(other.numerator)
            .ok_or(Error::Overflow)?;
        let d = self
            .denominator
            .checked_mul(other.denominator)
            .ok_or(Error::Overflow)?;
        Self::new(n, d)
    }
    pub fn div(self, other: Self) -> Result<Self, Error> {
        if other.numerator == 0 {
            return Err(Error::DivisionByZero);
        }
        let n = self
            .numerator
            .checked_mul(other.denominator)
            .ok_or(Error::Overflow)?;
        let d = self
            .denominator
            .checked_mul(other.numerator)
            .ok_or(Error::Overflow)?;
        Self::new(n, d)
    }
    pub fn modulo(self, other: Self) -> Result<Self, Error> {
        if self.denominator != 1 || other.denominator != 1 {
            return Err(Error::Unsupported("modulo requires integers"));
        }
        if other.numerator == 0 {
            return Err(Error::DivisionByZero);
        }
        Ok(Self::integer(
            self.numerator
                .checked_rem(other.numerator)
                .ok_or(Error::Overflow)?,
        ))
    }
    pub fn pow(self, exponent: u32) -> Result<Self, Error> {
        if exponent > MAX_EXPONENT {
            return Err(Error::LimitExceeded("exponent"));
        }
        let mut n = 1i128;
        let mut d = 1i128;
        for _ in 0..exponent {
            n = n.checked_mul(self.numerator).ok_or(Error::Overflow)?;
            d = d.checked_mul(self.denominator).ok_or(Error::Overflow)?;
        }
        Self::new(n, d)
    }
    pub fn as_text(self) -> String {
        if self.denominator == 1 {
            return format!("{}", self.numerator);
        }
        let mut denominator = self.denominator;
        let mut twos = 0;
        while denominator % 2 == 0 {
            denominator /= 2;
            twos += 1;
        }
        let mut fives = 0;
        while denominator % 5 == 0 {
            denominator /= 5;
            fives += 1;
        }
        if denominator == 1 {
            let places = core::cmp::max(twos, fives);
            let Some(scale) = 10i128.checked_pow(places) else {
                return format!("{}/{}", self.numerator, self.denominator);
            };
            let Some(scaled) = self.numerator.checked_mul(scale / self.denominator) else {
                return format!("{}/{}", self.numerator, self.denominator);
            };
            let negative = scaled < 0;
            let digits = format!(
                "{:0width$}",
                scaled.unsigned_abs(),
                width = places as usize + 1
            );
            let split = digits.len().saturating_sub(places as usize);
            let whole = if split == 0 { "0" } else { &digits[..split] };
            let frac = if split == digits.len() {
                ""
            } else {
                &digits[split..]
            };
            let frac = frac.trim_end_matches('0');
            if frac.is_empty() {
                return format!("{}{}", if negative { "-" } else { "" }, whole);
            }
            return format!("{}{}.{}", if negative { "-" } else { "" }, whole, frac);
        }
        format!("{}/{}", self.numerator, self.denominator)
    }
    fn combine(
        self,
        other: Self,
        add: impl Fn(i128, i128) -> Option<i128>,
        mul: impl Fn(i128, i128) -> Option<i128>,
    ) -> Result<Self, Error> {
        let left = mul(self.numerator, other.denominator).ok_or(Error::Overflow)?;
        let right = mul(other.numerator, self.denominator).ok_or(Error::Overflow)?;
        let numerator = add(left, right).ok_or(Error::Overflow)?;
        let denominator = mul(self.denominator, other.denominator).ok_or(Error::Overflow)?;
        Self::new(numerator, denominator)
    }
}

fn gcd(mut a: u128, mut b: u128) -> u128 {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    if a == 0 {
        1
    } else {
        a
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Value {
    Number(Rational),
    Boolean(bool),
}

impl Value {
    pub fn as_text(self) -> String {
        match self {
            Self::Number(n) => n.as_text(),
            Self::Boolean(v) => {
                if v {
                    "TRUE".into()
                } else {
                    "FALSE".into()
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    InvalidExpression,
    InvalidOperandType,
    DivisionByZero,
    Overflow,
    Unsupported(&'static str),
    LimitExceeded(&'static str),
    EmptyInput,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}",
            match self {
                Self::InvalidExpression => "invalid expression",
                Self::InvalidOperandType => "invalid operand type",
                Self::DivisionByZero => "division by zero",
                Self::Overflow => "numeric overflow",
                Self::Unsupported(s) => s,
                Self::LimitExceeded(s) => match *s {
                    "exponent" => "exponent exceeds the resource limit",
                    _ => "resource limit exceeded",
                },
                Self::EmptyInput => "empty expression",
            }
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinaryOp {
    Add,
    Subtract,
    Multiply,
    Divide,
    Modulo,
    Power,
    Equal,
    NotEqual,
    Less,
    LessEqual,
    Greater,
    GreaterEqual,
    And,
    Or,
    Xor,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnaryOp {
    Plus,
    Minus,
    Not,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Expr {
    Value(Value),
    Unary(UnaryOp, Box<Expr>),
    Binary(BinaryOp, Box<Expr>, Box<Expr>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TraceStep {
    pub operation: BinaryOp,
    pub left: Value,
    pub right: Value,
    pub result: Value,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComputationResult {
    pub value: Value,
    pub expression: Expr,
    pub trace: Vec<TraceStep>,
    pub operation_count: usize,
    pub engine_version: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComputationRequest {
    pub expression: String,
    pub trace: bool,
}
impl ComputationRequest {
    pub fn expression(expression: &str) -> Self {
        Self {
            expression: expression.into(),
            trace: false,
        }
    }
    pub fn with_trace(mut self) -> Self {
        self.trace = true;
        self
    }
}

pub fn evaluate(request: &ComputationRequest) -> Result<ComputationResult, Error> {
    if request.expression.trim().is_empty() {
        return Err(Error::EmptyInput);
    }
    if request.expression.len() > MAX_INPUT_BYTES {
        return Err(Error::LimitExceeded("input"));
    }
    let tokens = Lexer::new(&request.expression).lex()?;
    let mut parser = Parser::new(tokens);
    let expression = parser.parse()?;
    if parser.position != parser.tokens.len() {
        return Err(Error::InvalidExpression);
    }
    let mut trace = Vec::new();
    let mut count = 0;
    let value = eval(&expression, &mut trace, &mut count, request.trace, 0)?;
    Ok(ComputationResult {
        value,
        expression,
        trace,
        operation_count: count,
        engine_version: ENGINE_VERSION,
    })
}

pub fn compute_binary(operation: BinaryOp, left: Value, right: Value) -> Result<Value, Error> {
    apply(operation, left, right, None)
}

fn eval(
    expr: &Expr,
    trace: &mut Vec<TraceStep>,
    count: &mut usize,
    keep_trace: bool,
    depth: usize,
) -> Result<Value, Error> {
    if depth > MAX_DEPTH {
        return Err(Error::LimitExceeded("nesting"));
    }
    match expr {
        Expr::Value(v) => Ok(*v),
        Expr::Unary(op, child) => {
            let value = eval(child, trace, count, keep_trace, depth + 1)?;
            match (op, value) {
                (UnaryOp::Plus, Value::Number(n)) => Ok(Value::Number(n)),
                (UnaryOp::Minus, Value::Number(n)) => {
                    Ok(Value::Number(Rational::new(-n.numerator, n.denominator)?))
                }
                (UnaryOp::Not, Value::Boolean(v)) => Ok(Value::Boolean(!v)),
                _ => Err(Error::InvalidOperandType),
            }
        }
        Expr::Binary(op, left, right) => {
            let l = eval(left, trace, count, keep_trace, depth + 1)?;
            let r = eval(right, trace, count, keep_trace, depth + 1)?;
            let result = apply(*op, l, r, Some(count))?;
            if keep_trace {
                trace.push(TraceStep {
                    operation: *op,
                    left: l,
                    right: r,
                    result,
                });
            }
            Ok(result)
        }
    }
}

fn apply(
    op: BinaryOp,
    left: Value,
    right: Value,
    count: Option<&mut usize>,
) -> Result<Value, Error> {
    if let Some(count) = count {
        *count += 1;
        if *count > MAX_NODES {
            return Err(Error::LimitExceeded("operations"));
        }
    }
    match (op, left, right) {
        (BinaryOp::Add, Value::Number(a), Value::Number(b)) => Ok(Value::Number(a.add(b)?)),
        (BinaryOp::Subtract, Value::Number(a), Value::Number(b)) => Ok(Value::Number(a.sub(b)?)),
        (BinaryOp::Multiply, Value::Number(a), Value::Number(b)) => Ok(Value::Number(a.mul(b)?)),
        (BinaryOp::Divide, Value::Number(a), Value::Number(b)) => Ok(Value::Number(a.div(b)?)),
        (BinaryOp::Modulo, Value::Number(a), Value::Number(b)) => Ok(Value::Number(a.modulo(b)?)),
        (BinaryOp::Power, Value::Number(a), Value::Number(b))
            if b.denominator == 1 && b.numerator >= 0 =>
        {
            Ok(Value::Number(a.pow(b.numerator as u32)?))
        }
        (BinaryOp::Equal, a, b) => Ok(Value::Boolean(a == b)),
        (BinaryOp::NotEqual, a, b) => Ok(Value::Boolean(a != b)),
        (BinaryOp::Less, Value::Number(a), Value::Number(b)) => Ok(Value::Boolean(
            a.numerator
                .checked_mul(b.denominator)
                .ok_or(Error::Overflow)?
                < b.numerator
                    .checked_mul(a.denominator)
                    .ok_or(Error::Overflow)?,
        )),
        (BinaryOp::LessEqual, Value::Number(a), Value::Number(b)) => Ok(Value::Boolean(
            a.numerator
                .checked_mul(b.denominator)
                .ok_or(Error::Overflow)?
                <= b.numerator
                    .checked_mul(a.denominator)
                    .ok_or(Error::Overflow)?,
        )),
        (BinaryOp::Greater, Value::Number(a), Value::Number(b)) => Ok(Value::Boolean(
            a.numerator
                .checked_mul(b.denominator)
                .ok_or(Error::Overflow)?
                > b.numerator
                    .checked_mul(a.denominator)
                    .ok_or(Error::Overflow)?,
        )),
        (BinaryOp::GreaterEqual, Value::Number(a), Value::Number(b)) => Ok(Value::Boolean(
            a.numerator
                .checked_mul(b.denominator)
                .ok_or(Error::Overflow)?
                >= b.numerator
                    .checked_mul(a.denominator)
                    .ok_or(Error::Overflow)?,
        )),
        (BinaryOp::And, Value::Boolean(a), Value::Boolean(b)) => Ok(Value::Boolean(a && b)),
        (BinaryOp::Or, Value::Boolean(a), Value::Boolean(b)) => Ok(Value::Boolean(a || b)),
        (BinaryOp::Xor, Value::Boolean(a), Value::Boolean(b)) => Ok(Value::Boolean(a ^ b)),
        _ => Err(Error::InvalidOperandType),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Token {
    Number(Rational),
    Boolean(bool),
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    Caret,
    Bang,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    And,
    Or,
    Xor,
    LParen,
    RParen,
}
struct Lexer<'a> {
    input: &'a str,
    position: usize,
}
impl<'a> Lexer<'a> {
    fn new(input: &'a str) -> Self {
        Self { input, position: 0 }
    }
    fn lex(mut self) -> Result<Vec<Token>, Error> {
        let mut out = Vec::new();
        let chars: Vec<char> = self.input.chars().collect();
        while self.position < chars.len() {
            let c = chars[self.position];
            if c.is_whitespace() {
                self.position += 1;
                continue;
            }
            let token = match c {
                '+' => {
                    self.position += 1;
                    Token::Plus
                }
                '-' | '−' => {
                    self.position += 1;
                    Token::Minus
                }
                '*' | '×' => {
                    self.position += 1;
                    Token::Star
                }
                '/' | '÷' => {
                    self.position += 1;
                    Token::Slash
                }
                '%' => {
                    self.position += 1;
                    Token::Percent
                }
                '^' => {
                    self.position += 1;
                    Token::Caret
                }
                '(' => {
                    self.position += 1;
                    Token::LParen
                }
                ')' => {
                    self.position += 1;
                    Token::RParen
                }
                '!' => {
                    self.position += 1;
                    if self.position < chars.len() && chars[self.position] == '=' {
                        self.position += 1;
                        Token::Ne
                    } else {
                        Token::Bang
                    }
                }
                '=' => {
                    self.position += 1;
                    if self.position < chars.len() && chars[self.position] == '=' {
                        self.position += 1;
                    }
                    Token::Eq
                }
                '<' => {
                    self.position += 1;
                    if self.position < chars.len() && chars[self.position] == '=' {
                        self.position += 1;
                        Token::Le
                    } else {
                        Token::Lt
                    }
                }
                '>' => {
                    self.position += 1;
                    if self.position < chars.len() && chars[self.position] == '=' {
                        self.position += 1;
                        Token::Ge
                    } else {
                        Token::Gt
                    }
                }
                c if c.is_ascii_digit() || c == '.' => {
                    let start = self.position;
                    let mut dots = 0;
                    while self.position < chars.len()
                        && (chars[self.position].is_ascii_digit() || chars[self.position] == '.')
                    {
                        if chars[self.position] == '.' {
                            dots += 1;
                        }
                        self.position += 1;
                    }
                    if dots > 1 {
                        return Err(Error::InvalidExpression);
                    }
                    Token::Number(parse_number(&chars[start..self.position])?)
                }
                c if c.is_ascii_alphabetic() => {
                    let start = self.position;
                    while self.position < chars.len() && chars[self.position].is_ascii_alphabetic()
                    {
                        self.position += 1;
                    }
                    match chars[start..self.position]
                        .iter()
                        .collect::<String>()
                        .to_ascii_lowercase()
                        .as_str()
                    {
                        "true" => Token::Boolean(true),
                        "false" => Token::Boolean(false),
                        "and" => Token::And,
                        "or" => Token::Or,
                        "xor" => Token::Xor,
                        "not" => Token::Bang,
                        _ => return Err(Error::InvalidExpression),
                    }
                }
                _ => return Err(Error::InvalidExpression),
            };
            out.push(token);
            if out.len() > MAX_NODES {
                return Err(Error::LimitExceeded("nodes"));
            }
        }
        Ok(out)
    }
}
fn parse_number(chars: &[char]) -> Result<Rational, Error> {
    let text: String = chars.iter().collect();
    let digits = text.chars().filter(|c| c.is_ascii_digit()).count();
    if digits == 0 || digits > MAX_LITERAL_DIGITS {
        return Err(Error::InvalidExpression);
    }
    let mut parts = text.split('.');
    let whole = parts.next().unwrap_or("");
    let frac = parts.next().unwrap_or("");
    let scale = 10i128
        .checked_pow(frac.len() as u32)
        .ok_or(Error::Overflow)?;
    let ntext = alloc::format!("{}{}", if whole.is_empty() { "0" } else { whole }, frac);
    let n = ntext.parse::<i128>().map_err(|_| Error::Overflow)?;
    Rational::new(n, scale)
}

struct Parser {
    tokens: Vec<Token>,
    position: usize,
}
impl Parser {
    fn new(tokens: Vec<Token>) -> Self {
        Self {
            tokens,
            position: 0,
        }
    }
    fn parse(&mut self) -> Result<Expr, Error> {
        self.parse_or()
    }
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.position)
    }
    fn take(&mut self) -> Option<Token> {
        let t = self.tokens.get(self.position).cloned();
        self.position += usize::from(t.is_some());
        t
    }
    fn parse_or(&mut self) -> Result<Expr, Error> {
        let mut e = self.parse_xor()?;
        while matches!(self.peek(), Some(Token::Or)) {
            self.take();
            e = Expr::Binary(BinaryOp::Or, Box::new(e), Box::new(self.parse_xor()?));
        }
        Ok(e)
    }
    fn parse_xor(&mut self) -> Result<Expr, Error> {
        let mut e = self.parse_and()?;
        while matches!(self.peek(), Some(Token::Xor)) {
            self.take();
            e = Expr::Binary(BinaryOp::Xor, Box::new(e), Box::new(self.parse_and()?));
        }
        Ok(e)
    }
    fn parse_and(&mut self) -> Result<Expr, Error> {
        let mut e = self.parse_compare()?;
        while matches!(self.peek(), Some(Token::And)) {
            self.take();
            e = Expr::Binary(BinaryOp::And, Box::new(e), Box::new(self.parse_compare()?));
        }
        Ok(e)
    }
    fn parse_compare(&mut self) -> Result<Expr, Error> {
        let mut e = self.parse_add()?;
        loop {
            let op = match self.peek() {
                Some(Token::Eq) => BinaryOp::Equal,
                Some(Token::Ne) => BinaryOp::NotEqual,
                Some(Token::Lt) => BinaryOp::Less,
                Some(Token::Le) => BinaryOp::LessEqual,
                Some(Token::Gt) => BinaryOp::Greater,
                Some(Token::Ge) => BinaryOp::GreaterEqual,
                _ => break,
            };
            self.take();
            e = Expr::Binary(op, Box::new(e), Box::new(self.parse_add()?));
        }
        Ok(e)
    }
    fn parse_add(&mut self) -> Result<Expr, Error> {
        let mut e = self.parse_mul()?;
        loop {
            let op = match self.peek() {
                Some(Token::Plus) => BinaryOp::Add,
                Some(Token::Minus) => BinaryOp::Subtract,
                _ => break,
            };
            self.take();
            e = Expr::Binary(op, Box::new(e), Box::new(self.parse_mul()?));
        }
        Ok(e)
    }
    fn parse_mul(&mut self) -> Result<Expr, Error> {
        let mut e = self.parse_power()?;
        loop {
            let op = match self.peek() {
                Some(Token::Star) => BinaryOp::Multiply,
                Some(Token::Slash) => BinaryOp::Divide,
                Some(Token::Percent) => BinaryOp::Modulo,
                _ => break,
            };
            self.take();
            e = Expr::Binary(op, Box::new(e), Box::new(self.parse_power()?));
        }
        Ok(e)
    }
    fn parse_power(&mut self) -> Result<Expr, Error> {
        let e = self.parse_unary()?;
        if matches!(self.peek(), Some(Token::Caret)) {
            self.take();
            Ok(Expr::Binary(
                BinaryOp::Power,
                Box::new(e),
                Box::new(self.parse_power()?),
            ))
        } else {
            Ok(e)
        }
    }
    fn parse_unary(&mut self) -> Result<Expr, Error> {
        match self.peek() {
            Some(Token::Plus) => {
                self.take();
                Ok(Expr::Unary(UnaryOp::Plus, Box::new(self.parse_unary()?)))
            }
            Some(Token::Minus) => {
                self.take();
                Ok(Expr::Unary(UnaryOp::Minus, Box::new(self.parse_unary()?)))
            }
            Some(Token::Bang) => {
                self.take();
                Ok(Expr::Unary(UnaryOp::Not, Box::new(self.parse_unary()?)))
            }
            _ => self.parse_atom(),
        }
    }
    fn parse_atom(&mut self) -> Result<Expr, Error> {
        match self.take() {
            Some(Token::Number(n)) => Ok(Expr::Value(Value::Number(n))),
            Some(Token::Boolean(v)) => Ok(Expr::Value(Value::Boolean(v))),
            Some(Token::LParen) => {
                let e = self.parse_or()?;
                if !matches!(self.take(), Some(Token::RParen)) {
                    Err(Error::InvalidExpression)
                } else {
                    Ok(e)
                }
            }
            _ => Err(Error::InvalidExpression),
        }
    }
}

mod english;
pub use english::number_word;

pub fn recognize_request(input: &str) -> Option<Result<ComputationRequest, Error>> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.len() > MAX_INPUT_BYTES {
        return trimmed
            .split_whitespace()
            .next()
            .is_some_and(|word| word.eq_ignore_ascii_case("calculate"))
            .then_some(Err(Error::LimitExceeded("input")));
    }
    let lower = trimmed.to_ascii_lowercase();
    if let Some(request) = english::recognize(&lower) {
        return Some(request);
    }
    let symbolic = lower.trim_end_matches('?').trim_end();
    let expression = symbolic
        .strip_prefix("calculate ")
        .or_else(|| symbolic.strip_prefix("what is "))
        .unwrap_or(symbolic);
    if let Some((pct, base)) = expression.split_once("% of ") {
        if expression != symbolic && Lexer::new(pct).lex().is_ok() && Lexer::new(base).lex().is_ok()
        {
            return Some(Ok(ComputationRequest::expression(&format!(
                "({pct}) * ({base}) / 100"
            ))));
        }
    }
    if let Some((left, right)) = symbolic
        .strip_prefix("is ")
        .and_then(|s| s.split_once(" greater than "))
    {
        if Lexer::new(left).lex().is_ok() && Lexer::new(right).lex().is_ok() {
            return Some(Ok(ComputationRequest::expression(&format!(
                "({left}) > ({right})"
            ))));
        }
    }
    if expression
        .chars()
        .all(|c| c.is_ascii_digit() || c.is_ascii_whitespace() || "+-*/%^().<>=!×÷−".contains(c))
        || is_boolean_candidate(expression)
    {
        return Some(Ok(ComputationRequest::expression(expression)));
    }
    if lower == "calculate" || lower.starts_with("calculate ") {
        return Some(Err(Error::InvalidExpression));
    }
    None
}

fn is_boolean_candidate(input: &str) -> bool {
    let mut saw_boolean = false;
    let chars: Vec<char> = input.chars().collect();
    let mut index = 0;
    while index < chars.len() {
        if chars[index].is_ascii_alphabetic() {
            let start = index;
            while index < chars.len() && chars[index].is_ascii_alphabetic() {
                index += 1;
            }
            let word: String = chars[start..index].iter().collect();
            if !matches!(
                word.to_ascii_lowercase().as_str(),
                "true" | "false" | "and" | "or" | "xor" | "not"
            ) {
                return false;
            }
            saw_boolean = true;
        } else {
            index += 1;
        }
    }
    saw_boolean
}

#[cfg(test)]
mod tests {
    use super::*;
    fn value(s: &str) -> Value {
        evaluate(&ComputationRequest::expression(s)).unwrap().value
    }
    #[test]
    fn arithmetic() {
        assert_eq!(value("2 + 3 * 4"), Value::Number(Rational::integer(14)));
        assert_eq!(value("(5 + 7) * 2"), Value::Number(Rational::integer(24)));
        assert_eq!(value("1 / 4"), Value::Number(Rational::new(1, 4).unwrap()));
    }
    #[test]
    fn boolean() {
        assert_eq!(value("TRUE AND NOT FALSE"), Value::Boolean(true));
        assert_eq!(value("9 > 4"), Value::Boolean(true));
    }
    #[test]
    fn rejects() {
        assert_eq!(
            evaluate(&ComputationRequest::expression("1 / 0")).unwrap_err(),
            Error::DivisionByZero
        );
        assert!(recognize_request("What does 2 * 2 mean in Rust?").is_none());
    }
}
