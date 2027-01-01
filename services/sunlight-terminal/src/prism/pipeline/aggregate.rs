use super::*;
use core::cmp::Ordering;

pub(super) fn keys<'a>(p: &Params<'a>) -> Result<Vec<&'a str>> {
    let Some(raw) = p.get("Property") else {
        return Ok(Vec::new());
    };
    let keys: Vec<_> = raw.split(',').map(str::trim).collect();
    if keys.iter().any(|s| s.is_empty()) {
        return Err(invalid(raw, "Expected a property name."));
    }
    let mut seen = alloc::collections::BTreeSet::new();
    if keys.iter().any(|k| !seen.insert(k.to_ascii_lowercase())) {
        return Err(invalid(raw, "Duplicate property."));
    }
    Ok(keys)
}

fn number(value: &Value) -> Option<f64> {
    match value {
        Value::Int(n) => Some(*n as f64),
        Value::UInt(n) => Some(*n as f64),
        Value::Float(n) => Some(*n),
        _ => None,
    }
}

// Avoid collapsing distinct integers above 2^53 into the same float.
fn float_integer(x: f64, y: i128) -> Ordering {
    if x.is_nan() {
        return x.total_cmp(&0.0);
    }
    (x as i128).cmp(&y).then_with(|| x.total_cmp(&(y as f64)))
}

fn order(a: &Value, b: &Value, case: bool) -> Ordering {
    use Value::*;
    fn rank(v: &Value) -> u8 {
        match v {
            Int(_) | UInt(_) | Float(_) => 0,
            String(_) => 1,
            Bool(_) => 2,
            DateTime(_) => 3,
            Null => 4,
            Object(_) => 5,
            Array(_) => 6,
        }
    }
    match (a, b) {
        (Int(x), Int(y)) => x.cmp(y),
        (UInt(x), UInt(y)) => x.cmp(y),
        (Int(x), UInt(y)) => (*x as i128).cmp(&(*y as i128)),
        (UInt(x), Int(y)) => (*x as i128).cmp(&(*y as i128)),
        (String(x), String(y)) if !case => x
            .chars()
            .flat_map(char::to_lowercase)
            .cmp(y.chars().flat_map(char::to_lowercase)),
        (String(x), String(y)) => x.cmp(y),
        (Bool(x), Bool(y)) => x.cmp(y),
        (DateTime(x), DateTime(y)) => x.cmp(y),
        (Object(x), Object(y)) => x.type_name.cmp(&y.type_name),
        (Array(x), Array(y)) => x.len().cmp(&y.len()),
        (Float(x), Float(y)) => x.total_cmp(y),
        (Float(x), Int(y)) => float_integer(*x, *y as i128),
        (Float(x), UInt(y)) => float_integer(*x, *y as i128),
        (Int(x), Float(y)) => float_integer(*y, *x as i128).reverse(),
        (UInt(x), Float(y)) => float_integer(*y, *x as i128).reverse(),
        _ => rank(a).cmp(&rank(b)),
    }
}

pub(super) fn sort<'a>(
    p: Params<'a>,
    input: Stream<'a>,
    report: impl Fn(Object) + 'a,
) -> Result<Stream<'a>> {
    p.require("Property")?;
    let keys = keys(&p)?;
    let case = p.has("CaseSensitive");
    let desc = p.has("Descending");
    let unique = p.has("Unique");
    // Defer draining until the downstream stage asks for a row.
    Ok(Box::new(
        core::iter::once_with(move || {
            let mut rows: Vec<_> = input
                .filter(|row| {
                    if let Some(k) = keys.iter().find(|k| row.get(k).is_none()) {
                        report(Object::error(
                            "InvalidArgument",
                            "PropertyNotFound",
                            k,
                            &format!("The property '{k}' cannot be found."),
                        ));
                        return false;
                    }
                    true
                })
                .collect();
            let compare = |a: &Object, b: &Object| {
                for k in &keys {
                    let cmp = order(a.get(k).unwrap(), b.get(k).unwrap(), case);
                    if !cmp.is_eq() {
                        return if desc { cmp.reverse() } else { cmp };
                    }
                }
                Ordering::Equal
            };
            rows.sort_by(compare);
            if unique {
                rows.dedup_by(|a, b| compare(a, b).is_eq())
            }
            rows
        })
        .flatten(),
    ))
}

pub(super) fn select<'a>(
    p: Params<'a>,
    input: Stream<'a>,
    report: impl Fn(Object) + 'a,
) -> Result<Stream<'a>> {
    let keys = keys(&p)?;
    let expand = p.get("ExpandProperty");
    if expand.is_some() && !keys.is_empty() {
        return Err(invalid(
            "ExpandProperty",
            "Cannot combine Property and ExpandProperty.",
        ));
    }
    let count = |name: &str| {
        p.get(name)
            .map(|s| {
                s.parse::<usize>().map_err(|_| {
                    invalid(
                        s,
                        &format!("Parameter '-{name}' must be greater than or equal to 0."),
                    )
                })
            })
            .transpose()
    };
    let skip = count("Skip")?.unwrap_or(0);
    let first = count("First")?.unwrap_or(usize::MAX);
    let last = count("Last")?;
    let unique = p.has("Unique");
    let input = input.skip(skip).take(first);
    let rows: Stream = if let Some(n) = last {
        Box::new(
            core::iter::once_with(move || {
                let mut tail = alloc::collections::VecDeque::new();
                if n > 0 {
                    for row in input {
                        if tail.len() == n {
                            tail.pop_front();
                        }
                        tail.push_back(row)
                    }
                }
                tail
            })
            .flatten(),
        )
    } else {
        Box::new(input)
    };
    let mut seen = Vec::new();
    Ok(Box::new(rows.filter_map(move |mut row| {
        if let Some(key) = expand {
            let mut errors = Vec::new();
            let value = row.lookup(key, &mut errors);
            for e in errors {
                report(e)
            }
            row = filter::wrap(value)?;
        } else {
            if !keys.is_empty() {
                row.properties = keys
                    .iter()
                    .filter_map(|k| {
                        row.properties
                            .iter()
                            .find(|f| f.name.eq_ignore_ascii_case(k))
                            .cloned()
                    })
                    .collect();
            }
            row.type_name = format!("Selected.{}", row.type_name).into();
        }
        if unique {
            if seen.contains(&row) {
                return None;
            }
            seen.push(row.clone());
        }
        Some(row)
    })))
}

pub(super) fn measure<'a>(p: Params<'a>, input: Stream<'a>) -> Result<Stream<'a>> {
    let key = p.get("Property");
    Ok(Box::new(core::iter::once_with(move || {
        let rows: Vec<_> = input.collect();
        let mut count = 0;
        let mut sum = 0.;
        let mut min = f64::INFINITY;
        let mut max = f64::NEG_INFINITY;
        for row in &rows {
            let Some(n) = row.get(key.unwrap_or("Value")).and_then(number) else {
                continue;
            };
            count += 1;
            sum += n;
            min = min.min(n);
            max = max.max(n);
        }
        let average = if count == 0 {
            min = 0.;
            max = 0.;
            0.
        } else {
            sum / count as f64
        };
        if key.is_none() {
            count = rows.len() as u64
        }
        Object::new(
            "GenericMeasureInfo",
            [
                ("Count", Value::UInt(count)),
                ("Average", Value::Float(average)),
                ("Sum", Value::Float(sum)),
                ("Minimum", Value::Float(min)),
                ("Maximum", Value::Float(max)),
            ],
        )
    })))
}
