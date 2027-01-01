pub(super) mod output;
use output::Presentation;
mod aggregate;
mod filter;
use super::{
    commands::{self, invalid, Params},
    object::{PipelineObject as Object, PropertyValue as Value},
    *,
};
use alloc::{boxed::Box, vec};
use core::cell::{Cell, RefCell};
pub(super) use filter::{comparison, predicate};

type Result<T> = core::result::Result<T, Object>;
pub(super) type Source<'a> = Box<dyn Iterator<Item = Result<Object>> + 'a>;
type Stream<'a> = Box<dyn Iterator<Item = Object> + 'a>;

#[cfg(test)]
pub(super) fn apply<'a>(
    cmd: &str,
    args: &'a [String],
    input: Stream<'a>,
    report: impl Fn(Object) + 'a,
) -> Result<Stream<'a>> {
    process(cmd, Params::parse(cmd, args)?, input, report)
}

fn process<'a>(
    cmd: &str,
    p: Params<'a>,
    input: Stream<'a>,
    report: impl Fn(Object) + 'a,
) -> Result<Stream<'a>> {
    match cmd {
        "Sort-Object" => aggregate::sort(p, input, report),
        "Select-Object" => aggregate::select(p, input, report),
        "Measure-Object" => aggregate::measure(p, input),
        "Where-Object" => filter::where_object(p, input, report),
        "ForEach-Object" => filter::each(p, input, report),
        _ => Err(invalid(cmd, "Expected a pipeline processor.")),
    }
}

fn processor(cmd: &str) -> bool {
    matches!(
        cmd,
        "Out-File"
            | "Tee-Object"
            | "Format-Table"
            | "Format-List"
            | "Where-Object"
            | "ForEach-Object"
            | "Sort-Object"
            | "Select-Object"
            | "Measure-Object"
    )
}

#[derive(Clone, Copy, PartialEq)]
enum Action {
    Continue,
    Silent,
    Ignore,
    Stop,
}
fn bind<'a>(cmd: &str, args: &'a [String]) -> Result<(Params<'a>, Action)> {
    let p = Params::parse(cmd, args)?;
    let raw = p.get("ErrorAction").unwrap_or("Continue");
    let action = match raw.to_ascii_lowercase().as_str() {
        "continue" => Action::Continue,
        "silentlycontinue" => Action::Silent,
        "ignore" => Action::Ignore,
        "stop" => Action::Stop,
        _ => {
            let message = format!(
                "Cannot bind parameter 'ErrorAction'. Cannot convert value '{raw}' to type 'ActionPreference'."
            );
            return Err(invalid(raw, &message));
        }
    };
    Ok((p, action))
}

struct Host<'a, C> {
    api: RefCell<&'a mut C>,
    errors: RefCell<&'a mut Vec<Object>>,
    ok: Cell<bool>,
    stopped: Cell<bool>,
}
impl<'a, C: ConsoleApi> Host<'a, C> {
    fn new(api: &'a mut C, errors: &'a mut Vec<Object>) -> Self {
        Self {
            api: RefCell::new(api),
            errors: RefCell::new(errors),
            ok: Cell::new(true),
            stopped: Cell::new(false),
        }
    }
    fn report(&self, cmd: &str, action: Action, e: Object) {
        if self.stopped.get() {
            return;
        }
        self.ok.set(false);
        if action == Action::Ignore {
            return;
        }
        if action == Action::Stop {
            self.stopped.set(true)
        }
        if action != Action::Silent {
            let msg = e
                .get("Exception")
                .map(ToString::to_string)
                .unwrap_or_default()
                .replace(char::is_control, " ");
            self.api
                .borrow_mut()
                .write_error(&format!("{cmd}: {msg}\r\n"));
        }
        let mut errors = self.errors.borrow_mut();
        if errors.len() == 32 {
            errors.remove(0);
        }
        errors.push(e);
    }
    // Check before pulling as well as after. A buffered stage can produce
    // a final object even if an upstream pull just raised Stop.
    fn guard<'b>(&'b self, mut input: Stream<'b>) -> Stream<'b> {
        Box::new(core::iter::from_fn(move || {
            if self.stopped.get() {
                return None;
            }
            input.next().filter(|_| !self.stopped.get())
        }))
    }
}
pub(super) fn parse_error(
    api: &mut impl ConsoleApi,
    errors: &mut Vec<Object>,
    cmd: &str,
    msg: &str,
) {
    Host::new(api, errors).report(
        cmd,
        Action::Stop,
        Object::error("ParserError", "ParseError", cmd, msg),
    )
}

pub(super) fn execute(
    api: &mut impl ConsoleApi,
    ns: &Namespace,
    cwd: &mut String,
    stages: &[Vec<String>],
    property: Option<&str>,
    errors: &mut Vec<Object>,
    variables: &Variables,
    redirected: bool,
) -> bool {
    let host = &Host::new(api, errors);
    let first = &stages[0];
    let name = commands::resolve(&first[0]).unwrap_or(&first[0]);
    let literal = script::constant(name);
    let start = usize::from(!processor(name));
    let (params, initial) = if literal.is_some()
        || start == 0
        || name.eq_ignore_ascii_case("$Error")
        || name.eq_ignore_ascii_case("echo")
    {
        (None, Action::Continue)
    } else {
        match bind(name, &first[1..]) {
            Ok((p, a)) => (Some(p), a),
            Err(e) => {
                host.report(name, Action::Stop, e);
                return false;
            }
        }
    };
    // Bind the entire chain before allowing a source to mutate the namespace.
    let slot = RefCell::new(None::<Source>);
    let source = core::iter::from_fn(|| loop {
        if host.stopped.get() {
            return None;
        }
        let result = slot.borrow_mut().as_mut()?.next()?;
        match result {
            Ok(row) => return Some(row),
            Err(e) => host.report(name, initial, e),
        }
    });
    let mut rows: Stream = Box::new(source);
    let mut last = name;
    let mut action = initial;
    let width = host.api.borrow().columns();
    let mut streaming = false;
    for (index, stage) in stages.iter().enumerate().skip(start) {
        let cmd = commands::resolve(&stage[0]).unwrap_or(&stage[0]);
        last = cmd;
        let result = bind(cmd, &stage[1..]).and_then(|(p, a)| {
            let a = if redirected && index + 1 == stages.len() {
                action
            } else {
                a
            };
            action = a;
            let report = move |e| host.report(cmd, a, e);
            if cmd == "Tee-Object" {
                if let Some(key) = p.get("Variable") {
                    if p.has("FilePath") || key.is_empty() {
                        return Err(invalid(key, "Expected a variable name or file path."));
                    }
                    return Ok(capture(variables, key, rows));
                }
            }
            if matches!(cmd, "Tee-Object" | "Out-File") {
                return output::file(
                    ns,
                    cwd,
                    p,
                    rows,
                    cmd == "Tee-Object",
                    Presentation::new(width, streaming),
                    report,
                );
            }
            if matches!(cmd, "Format-Table" | "Format-List") {
                let view = Presentation::new(width, streaming && !p.has("Property"));
                streaming = false;
                return output::formatted(p, rows, view, report);
            }
            streaming = matches!(cmd, "Where-Object" | "ForEach-Object");
            process(cmd, p, rows, report)
        });
        match result {
            Ok(stream) => rows = host.guard(stream),
            Err(e) => {
                let policy = if e.get("CategoryInfo") == Some(&Value::from("PermissionDenied")) {
                    action
                } else {
                    Action::Stop
                };
                host.report(cmd, policy, e);
                return false;
            }
        }
    }
    let result: Result<Source> = match params {
        Some(p) if name == "Get-ChildItem" => commands::child_stream(ns, cwd, p),
        Some(p) => commands::execute(ns, cwd, name, &p, &host.api, |e| {
            host.report(name, initial, e);
            !host.stopped.get()
        })
        .map(|v| Box::new(v.into_iter().map(Ok)) as Source),
        None if literal.is_some() => {
            Ok(Box::new(literal.and_then(filter::wrap).into_iter().map(Ok)))
        }
        None if name.eq_ignore_ascii_case("$Error") => {
            Ok(Box::new(host.errors.borrow().to_vec().into_iter().map(Ok)))
        }
        None if name.eq_ignore_ascii_case("echo") => {
            Ok(Box::new(core::iter::once(Ok(Object::new(
                "StringValue",
                [("Value", Value::String(first[1..].join(" ")))],
            )))))
        }
        None => Ok(Box::new(core::iter::empty())),
    };
    match result {
        Ok(source) => *slot.borrow_mut() = Some(source),
        Err(e) => {
            let terminating = commands::binding_error(&e);
            host.report(name, if terminating { Action::Stop } else { initial }, e);
            if host.stopped.get() {
                return false;
            }
        }
    }
    let mut view = Presentation::new(width, streaming);
    for row in rows {
        if let Some(key) = property {
            let mut errors = Vec::new();
            let v = row.lookup(key, &mut errors);
            for e in errors {
                host.report(last, action, e)
            }
            if v != Value::Null {
                output(*host.api.borrow_mut(), &format!("{v}\n"))
            }
        } else {
            let text = view.push(row);
            if !text.is_empty() {
                output(*host.api.borrow_mut(), &text)
            }
        }
    }
    let text = view.finish();
    if !text.is_empty() {
        output(*host.api.borrow_mut(), &text)
    }
    host.ok.get()
}

pub(super) fn argument_error(api: &mut impl ConsoleApi, errors: &mut Vec<Object>, error: Object) {
    Host::new(api, errors).report("Prism", Action::Stop, error)
}

pub(super) type Variables = RefCell<BTreeMap<String, Vec<Object>>>;
pub(super) fn capture<'a>(vars: &'a Variables, name: &'a str, input: Stream<'a>) -> Stream<'a> {
    vars.borrow_mut().insert(name.into(), Vec::new());
    Box::new(input.inspect(move |row| vars.borrow_mut().get_mut(name).unwrap().push(row.clone())))
}
