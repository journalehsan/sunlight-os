mod aggregate;
mod filter;
use super::{
    commands::{self, invalid, Params},
    object::{PipelineObject as Object, PropertyValue as Value},
    *,
};
use alloc::{boxed::Box, vec};
use core::cell::{Cell, RefCell};
pub(super) use filter::predicate;

type Result<T> = core::result::Result<T, Object>;
pub(super) type Source<'a> = Box<dyn Iterator<Item = Result<Object>> + 'a>;
type Stream<'a> = Box<dyn Iterator<Item = Object> + 'a>;

pub(super) fn apply<'a>(
    cmd: &str,
    args: &'a [String],
    input: Stream<'a>,
    report: impl Fn(Object) + 'a,
) -> Result<Stream<'a>> {
    let p = Params::parse(cmd, args)?;
    match cmd {
        "Sort-Object" => aggregate::sort(p, input, report),
        "Select-Object" => aggregate::select(p, input),
        "Measure-Object" => aggregate::measure(p, input),
        "Where-Object" => filter::where_object(p, input, report),
        "ForEach-Object" => filter::each(p, input),
        _ => Err(invalid(cmd, "Expected a pipeline processor.")),
    }
}

fn processor(cmd: &str) -> bool {
    matches!(
        cmd,
        "Where-Object" | "ForEach-Object" | "Sort-Object" | "Select-Object" | "Measure-Object"
    )
}

pub(super) fn execute(
    api: &mut impl ConsoleApi,
    ns: &Namespace,
    cwd: &mut String,
    stages: &[Vec<String>],
    property: Option<&str>,
) -> bool {
    let first = &stages[0];
    let name = commands::resolve(&first[0]).unwrap_or(&first[0]);
    let mut start = 1;
    let source: Result<Source> = if processor(name) {
        start = 0;
        Ok(Box::new(core::iter::empty()))
    } else if name == "Get-ChildItem" {
        Params::parse(name, &first[1..]).and_then(|p| commands::child_stream(ns, cwd, p))
    } else if name.eq_ignore_ascii_case("echo") {
        Ok(Box::new(core::iter::once(Ok(Object::new(
            "StringValue",
            [("Value", Value::String(first[1..].join(" ")))],
        )))))
    } else {
        commands::execute(ns, cwd, name, &first[1..], api)
            .map(|v| Box::new(v.into_iter().map(Ok)) as Source)
    };
    let api = RefCell::new(api);
    let ok = Cell::new(true);
    let error = |cmd: &str, e: Object| {
        ok.set(false);
        let msg = e
            .get("Exception")
            .map(ToString::to_string)
            .unwrap_or_default()
            .replace(char::is_control, " ");
        api.borrow_mut().write_error(&format!("{cmd}: {msg}\r\n"));
    };
    let source = match source {
        Ok(s) => s,
        Err(e) => {
            error(name, e);
            return false;
        }
    };
    let mut rows: Stream = Box::new(source.filter_map(|r| r.map_err(|e| error(name, e)).ok()));
    let mut last = name;
    for stage in &stages[start..] {
        let cmd = commands::resolve(&stage[0]).unwrap_or(&stage[0]);
        last = cmd;
        match apply(cmd, &stage[1..], rows, |e| error(cmd, e)) {
            Ok(stream) => rows = stream,
            Err(e) => {
                error(cmd, e);
                return false;
            }
        }
    }
    let streaming = matches!(last, "Where-Object" | "ForEach-Object");
    let mut table = Vec::new();
    let width = api.borrow().columns();
    let mut started = false;
    for row in rows {
        if let Some(key) = property {
            let mut errors = Vec::new();
            let v = row.lookup(key, &mut errors);
            for e in errors {
                error(last, e)
            }
            if v != Value::Null {
                output(*api.borrow_mut(), &format!("{v}\n"))
            }
        } else if matches!(
            row.type_name.as_ref(),
            "String" | "StringValue" | "PathInfo" | "Bool" | "ScalarValue"
        ) {
            if let Some(v) = row.get("Value").or_else(|| row.get("Path")) {
                output(*api.borrow_mut(), &format!("{v}\n"))
            }
        } else if streaming {
            output(
                *api.borrow_mut(),
                &format::stream_row(&row, width, !started),
            );
            started = true;
        } else {
            table.push(row)
        }
    }
    if started {
        output(*api.borrow_mut(), "\n")
    }
    if !table.is_empty() {
        output(*api.borrow_mut(), &format::table(&table, width))
    }
    ok.get()
}
