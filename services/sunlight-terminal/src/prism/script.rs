//! Prism expressions are data. Never submit the contents to the shell.
use super::{
    commands::invalid,
    object::{PipelineObject as Object, PropertyValue as Value},
    *,
};
use alloc::boxed::Box;
type Result<T> = core::result::Result<T, Object>;

pub(super) fn block(s: &str) -> Option<&str> {
    let mut depth = 0;
    let mut quote = None;
    let mut chars = s.char_indices();
    while let Some((i, c)) = chars.next() {
        if c == '\\' && quote != Some('\'') {
            chars.next();
            continue;
        }
        if let Some(q) = quote {
            if c == q {
                quote = None
            }
            continue;
        }
        match c {
            '\'' | '"' => quote = Some(c),
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(&s[..=i]);
                }
            }
            _ => {}
        }
    }
    None
}
pub(super) fn unknown(key: &str) -> Object {
    let name = key.trim_start_matches('$');
    invalid(key, &format!("Variable '{name}' cannot be found."))
}
pub(super) fn constant(s: &str) -> Option<Value> {
    match s.to_ascii_lowercase().as_str() {
        "$null" => Some(Value::Null),
        "$true" => Some(Value::Bool(true)),
        "$false" => Some(Value::Bool(false)),
        _ => None,
    }
}
pub(super) fn truth(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Int(i) => *i != 0,
        Value::UInt(i) => *i != 0,
        Value::Float(x) => *x != 0.,
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}
fn scalar(row: &Object) -> Option<&Value> {
    match row.type_name.as_ref() {
        "String" | "StringValue" | "Bool" | "ScalarValue" => row.get("Value"),
        _ => None,
    }
}
pub(super) fn member(v: &Value, name: &str, call: bool) -> Result<Option<Value>> {
    let (ty, value) = match v {
        Value::Object(o) => (o.type_name.as_ref(), scalar(o).unwrap_or(v)),
        Value::String(_) => ("StringValue", v),
        Value::Null => ("Null", v),
        _ => ("ScalarValue", v),
    };
    if !call {
        if let Value::Object(o) = v {
            if let Some(field) = o.get(name) {
                return Ok(Some(field.clone()));
            }
        }
    }
    if let Value::String(s) = value {
        match (name.to_ascii_lowercase().as_str(), call) {
            ("toupper", true) => return Ok(Some(Value::String(s.to_uppercase()))),
            ("tolower", true) => return Ok(Some(Value::String(s.to_lowercase()))),
            ("trim", true) => return Ok(Some(Value::String(s.trim().into()))),
            ("length", _) => return Ok(Some(Value::Int(s.encode_utf16().count() as i64))),
            _ => {}
        }
    }
    if !call {
        return Ok(None);
    }
    Err(Object::error(
        "InvalidOperation",
        "MethodNotFound",
        name,
        &format!("Method '{name}' cannot be found on type '{ty}'."),
    ))
}

pub(super) enum Expr {
    Item,
    Literal(Value),
    Member(Box<Expr>, String, bool),
    Not(Box<Expr>),
    Binary(String, Box<Expr>, Box<Expr>),
}
impl Expr {
    pub(super) fn eval(&self, row: &Object) -> Result<Value> {
        Ok(match self {
            Self::Item => scalar(row)
                .cloned()
                .unwrap_or_else(|| Value::Object(Box::new(row.clone()))),
            Self::Literal(v) => v.clone(),
            Self::Not(x) => Value::Bool(!truth(&x.eval(row)?)),
            Self::Member(x, key, call) => {
                let v = if matches!(**x, Self::Item) {
                    Value::Object(Box::new(row.clone()))
                } else {
                    x.eval(row)?
                };
                // As in the M3 filter, absent fields on heterogeneous input
                // (e.g. Length on a directory) are not a predicate error.
                member(&v, key, *call)?.unwrap_or(Value::Null)
            }
            Self::Binary(op, l, r) => {
                let a = l.eval(row)?;
                match op.as_str() {
                    "-and" => Value::Bool(truth(&a) && truth(&r.eval(row)?)),
                    "-or" => Value::Bool(truth(&a) || truth(&r.eval(row)?)),
                    "+" => Value::String(format!("{a}{}", r.eval(row)?)),
                    _ => {
                        let b = r.eval(row)?;
                        if a == Value::Null || b == Value::Null {
                            Value::Bool(match op.as_str() {
                                "-eq" | "-ge" | "-le" => a == b,
                                "-ne" => a != b,
                                _ => false,
                            })
                        } else {
                            let right = b.to_string();
                            let test = pipeline::comparison(op[1..].into(), &right)?;
                            Value::Bool(test(&a)?)
                        }
                    }
                }
            }
        })
    }
}

struct Parser<'a> {
    rest: &'a str,
    budget: usize,
}
fn syntax() -> Object {
    invalid("ScriptBlock", "Invalid expression.")
}
impl<'a> Parser<'a> {
    fn eat(&mut self, s: &str) -> bool {
        if let Some(rest) = self.rest.trim_start().strip_prefix(s) {
            self.rest = rest;
            true
        } else {
            false
        }
    }
    fn word(&mut self) -> &'a str {
        let s = self.rest.trim_start();
        let n = s
            .find(|c: char| !c.is_alphanumeric() && c != '_')
            .unwrap_or(s.len());
        self.rest = &s[n..];
        &s[..n]
    }
    fn spend(&mut self) -> Result<()> {
        self.budget = self.budget.checked_sub(1).ok_or_else(syntax)?;
        Ok(())
    }
    fn expr(&mut self, min: u8) -> Result<Expr> {
        self.spend()?;
        let s = self.rest.trim_start();
        let mut x = if self.eat("(") {
            let e = self.expr(0)?;
            if !self.eat(")") {
                return Err(syntax());
            }
            e
        } else if s.starts_with(['\'', '"']) {
            let q = s.chars().next().unwrap();
            let mut chars = s[1..].chars();
            let mut text = String::new();
            loop {
                let c = chars.next().ok_or_else(syntax)?;
                if c == q {
                    break;
                }
                text.push(if c == '\\' && q == '"' {
                    chars.next().ok_or_else(syntax)?
                } else {
                    c
                });
            }
            self.rest = chars.as_str();
            Expr::Literal(Value::String(text))
        } else if self.eat("$") {
            let key = format!("${}", self.word());
            if key == "$_" {
                Expr::Item
            } else {
                Expr::Literal(constant(&key).ok_or_else(|| unknown(&key))?)
            }
        } else {
            let negative = self.eat("-");
            let word = self.word();
            if negative && word.eq_ignore_ascii_case("not") {
                Expr::Not(Box::new(self.expr(5)?))
            } else {
                let num = if negative {
                    format!("-{word}")
                } else {
                    word.into()
                };
                Expr::Literal(
                    num.parse()
                        .map(Value::Int)
                        .or_else(|_| num.parse().map(Value::UInt))
                        .map_err(|_| syntax())?,
                )
            }
        };
        loop {
            if self.eat(".") {
                self.spend()?;
                let name = self.word();
                if name.is_empty() {
                    return Err(syntax());
                }
                x = Expr::Member(Box::new(x), name.into(), self.eat("()"));
                continue;
            }
            let before = self.rest;
            let raw = if self.eat("+") {
                String::from("+")
            } else if self.eat("-") {
                format!("-{}", self.word())
            } else {
                break;
            };
            let op = raw.to_ascii_lowercase();
            let prec = match op.as_str() {
                "-or" => 1,
                "-and" => 2,
                s if s.strip_prefix('-').is_some_and(pipeline::predicate) => 3,
                "+" => 4,
                _ => {
                    return Err(invalid(
                        &raw,
                        &format!("The operator '{raw}' is not supported on script blocks."),
                    ))
                }
            };
            if prec < min {
                self.rest = before;
                break;
            }
            x = Expr::Binary(op, Box::new(x), Box::new(self.expr(prec + 1)?))
        }
        Ok(x)
    }
}
pub(super) fn parse(s: &str) -> Result<Vec<Expr>> {
    let rest = s
        .strip_prefix('{')
        .and_then(|s| s.strip_suffix('}'))
        .ok_or_else(syntax)?;
    let mut p = Parser { rest, budget: 64 };
    let mut expressions = Vec::new();
    while !p.rest.trim().is_empty() {
        expressions.push(p.expr(0)?);
        if !p.eat(";") && !p.rest.trim().is_empty() {
            return Err(syntax());
        }
    }
    Ok(expressions)
}
