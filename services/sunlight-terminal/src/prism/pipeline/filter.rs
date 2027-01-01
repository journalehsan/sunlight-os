use super::*;
use core::cmp::Ordering;

pub(in crate::prism) fn predicate(key: &str) -> bool {
    matches!(
        key.to_ascii_lowercase().as_str(),
        "eq" | "ne"
            | "gt"
            | "ge"
            | "lt"
            | "le"
            | "like"
            | "notlike"
            | "match"
            | "notmatch"
            | "contains"
            | "notcontains"
    )
}

fn convert(value: &str, ty: &str) -> Object {
    invalid(
        value,
        &format!("Cannot convert value '{value}' to type '{ty}'."),
    )
}

fn compare(left: &Value, right: &str) -> Result<Ordering> {
    macro_rules! numeric {
        ($n:expr,$ty:literal) => {{
            $n.cmp(&right.parse().map_err(|_| convert(right, $ty))?)
        }};
    }
    Ok(match left {
        Value::String(s) => s.to_lowercase().cmp(&right.to_lowercase()),
        Value::Float(n) => n
            .partial_cmp(&right.parse().map_err(|_| convert(right, "Double"))?)
            .ok_or_else(|| convert(right, "Double"))?,
        Value::Int(n) => numeric!(n, "Int64"),
        Value::UInt(n) => numeric!(n, "UInt64"),
        Value::DateTime(n) => numeric!(n, "DateTime"),
        Value::Bool(b) => b.cmp(
            &right
                .to_ascii_lowercase()
                .parse()
                .map_err(|_| convert(right, "Boolean"))?,
        ),
        _ => return Err(convert(right, "Scalar")),
    })
}

pub(super) fn where_object<'a>(
    p: Params<'a>,
    input: Stream<'a>,
    report: impl Fn(Object) + 'a,
) -> Result<Stream<'a>> {
    if let Some(raw) = p.get("FilterScript") {
        if ["Property", "Operator", "Value"].iter().any(|k| p.has(k)) {
            return Err(invalid(
                raw,
                "Cannot combine a block and a property predicate.",
            ));
        }
        let expressions = script::parse(raw)?;
        return Ok(Box::new(input.filter(move |row| {
            let mut keep = false;
            for expr in &expressions {
                match expr.eval(row) {
                    Ok(v) => keep = script::truth(&v),
                    Err(e) => {
                        report(e);
                        return false;
                    }
                }
            }
            keep
        })));
    }
    let key = p.require("Property")?;
    let op = p.require("Operator")?.to_ascii_lowercase();
    if !predicate(&op) {
        return Err(invalid(&op, "Unknown comparison operator."));
    }
    let right = p.require("Value")?;
    let test = comparison(op, right)?;
    Ok(Box::new(input.filter(move |row| {
        row.get(key).is_some_and(|v| {
            test(v).unwrap_or_else(|e| {
                report(e);
                false
            })
        })
    })))
}

pub(super) fn wrap(value: Value) -> Option<Object> {
    match value {
        Value::Null => None,
        Value::Object(row) => Some(*row),
        Value::String(_) => Some(Object::new("StringValue", [("Value", value)])),
        Value::Bool(_) => Some(Object::new("Bool", [("Value", value)])),
        _ => Some(Object::new("ScalarValue", [("Value", value)])),
    }
}

pub(super) fn each<'a>(
    p: Params<'a>,
    input: Stream<'a>,
    report: impl Fn(Object) + 'a,
) -> Result<Stream<'a>> {
    if let Some(raw) = p.get("MemberName") {
        if p.has("Process") {
            return Err(invalid(raw, "Cannot combine Process and MemberName."));
        }
        let key = raw.strip_suffix("()").unwrap_or(raw);
        if key.is_empty() {
            return Err(invalid(raw, "Expected a member name."));
        }
        return Ok(Box::new(input.filter_map(move |row| match script::member(
            &Value::Object(Box::new(row)),
            key,
            key != raw,
        ) {
            Ok(value) => value.and_then(wrap),
            Err(e) => {
                report(e);
                None
            }
        })));
    }
    let key = p.require("Process")?;
    if key.starts_with('{') {
        let expressions = script::parse(key)?;
        // Keep only the current item until all its expressions have been pulled.
        let mut input = input;
        let mut current = None;
        let mut index = expressions.len();
        if index == 0 {
            return Ok(Box::new(core::iter::empty()));
        }
        return Ok(Box::new(core::iter::from_fn(move || loop {
            if index == expressions.len() {
                current = input.next();
                index = 0
            }
            let row = current.as_ref()?;
            let expr = &expressions[index];
            index += 1;
            match expr.eval(row) {
                Ok(value) => {
                    if let Some(row) = wrap(value) {
                        return Some(row);
                    }
                }
                Err(e) => report(e),
            }
        })));
    }
    if key.eq_ignore_ascii_case("Identity") {
        return Ok(Box::new(input.map(|mut row| {
            if row.type_name == "String" {
                row.type_name = "StringValue".into()
            }
            row
        })));
    }
    if key.is_empty() || key.contains(['{', '}', '(', ')']) {
        return Err(invalid(key, "Expected a property name."));
    }
    Ok(Box::new(input.flat_map(move |row| {
        let value = row
            .properties
            .into_iter()
            .find(|p| p.name.eq_ignore_ascii_case(key))
            .map(|p| p.value);
        match value {
            None | Some(Value::Null) => Vec::new(),
            Some(Value::Array(a)) => a,
            Some(v) => vec![v],
        }
        .into_iter()
        .filter_map(wrap)
    })))
}

pub(in crate::prism) fn comparison<'a>(
    op: String,
    right: &'a str,
) -> Result<impl Fn(&Value) -> Result<bool> + 'a> {
    let regex = if matches!(op.as_str(), "match" | "notmatch" | "like" | "notlike") {
        let pattern = if op.ends_with("like") {
            let escaped = regex::escape(right)
                .replace(r"\*", ".*")
                .replace(r"\?", ".");
            format!(r"\A{escaped}\z")
        } else {
            right.into()
        };
        Some(
            regex::RegexBuilder::new(&pattern)
                .case_insensitive(true)
                .size_limit(1024 * 1024)
                .build()
                .map_err(|_| invalid(right, "Invalid pattern."))?,
        )
    } else {
        None
    };
    let test = move |left: &Value| -> Result<bool> {
        if let Some(re) = &regex {
            let Value::String(s) = left else {
                return Err(convert(right, "String"));
            };
            return Ok(re.is_match(s) != op.starts_with("not"));
        }
        if op.ends_with("contains") {
            let values = if let Value::Array(a) = left {
                a.as_slice()
            } else {
                core::slice::from_ref(left)
            };
            for v in values {
                if compare(v, right)?.is_eq() {
                    return Ok(op == "contains");
                }
            }
            return Ok(op == "notcontains");
        }
        let ord = compare(left, right)?;
        Ok(match op.as_str() {
            "eq" => ord.is_eq(),
            "ne" => ord.is_ne(),
            "gt" => ord.is_gt(),
            "ge" => ord.is_ge(),
            "lt" => ord.is_lt(),
            "le" => ord.is_le(),
            _ => unreachable!(),
        })
    };
    Ok(test)
}
