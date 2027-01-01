use super::*;
use crate::scoped::WriteMode;

// Shared by the console and file sinks. M2 auto-width tables need the
// complete group. Scalars and fixed-width streams produce text immediately.
pub(super) struct Presentation {
    width: usize,
    streaming: bool,
    previous: Option<alloc::borrow::Cow<'static, str>>,
    table: Vec<Object>,
}
impl Presentation {
    pub(super) fn new(width: usize, streaming: bool) -> Self {
        Self {
            width,
            streaming,
            previous: None,
            table: Vec::new(),
        }
    }
    pub(super) fn push(&mut self, row: Object) -> String {
        match row.type_name.as_ref() {
            "String" | "StringValue" | "PathInfo" | "Bool" | "ScalarValue" => row
                .get("Value")
                .or_else(|| row.get("Path"))
                .map(|v| format!("{v}\n"))
                .unwrap_or_default(),
            _ if self.streaming => {
                let text = format::stream_row(
                    &row,
                    self.width,
                    self.previous.as_ref() != Some(&row.type_name),
                );
                self.previous = Some(row.type_name);
                text
            }
            _ => {
                self.table.push(row);
                String::new()
            }
        }
    }
    pub(super) fn finish(&mut self) -> String {
        if self.previous.take().is_some() {
            return "\n".into();
        }
        format::table(&core::mem::take(&mut self.table), self.width)
    }
}

fn write_error(raw: &str, f: crate::scoped::Failure) -> Object {
    let mut error = commands::error(raw, f);
    let reason = error.get("Exception").unwrap().to_string();
    if let Some(field) = error.properties.iter_mut().find(|p| p.name == "Exception") {
        field.value = Value::String(format!("The file '{}' cannot be written: {reason}", raw));
    }
    error
}

struct File<'a> {
    ns: &'a Namespace,
    path: String,
    raw: &'a str,
    mode: WriteMode,
    report: Box<dyn Fn(Object) + 'a>,
    failed: bool,
    view: Presentation,
}
impl File<'_> {
    fn write(&mut self, text: &str) {
        if self.failed {
            return;
        }
        if let Err(f) = self
            .ns
            .write(&self.path, console_bytes(text).as_bytes(), self.mode)
        {
            self.failed = true;
            (self.report)(write_error(self.raw, f));
        }
        self.mode = WriteMode::Append;
    }
    fn flush(&mut self) {
        let text = self.view.finish();
        if !text.is_empty() {
            self.write(&text)
        }
    }
}
impl Drop for File<'_> {
    fn drop(&mut self) {
        // A downstream -First can stop pulling Tee before EOF.
        self.flush()
    }
}

pub(super) fn file<'a>(
    ns: &'a Namespace,
    cwd: &str,
    p: Params<'a>,
    mut rows: Stream<'a>,
    tee: bool,
    view: Presentation,
    report: impl Fn(Object) + 'a,
) -> Result<Stream<'a>> {
    let raw = p.require("FilePath")?;
    if p.get("Encoding")
        .is_some_and(|e| !e.eq_ignore_ascii_case("utf8") && !e.eq_ignore_ascii_case("utf-8"))
    {
        return Err(invalid(raw, "Only utf8 encoding is supported."));
    }
    let path = commands::normalize(cwd, raw)?;
    ns.check_write(&path).map_err(|f| write_error(raw, f))?;
    let mode = if p.has("Append") {
        WriteMode::Append
    } else {
        WriteMode::Replace
    };
    let mut file = File {
        ns,
        path,
        raw,
        mode,
        view,
        failed: false,
        report: Box::new(report),
    };
    let mut started = false;
    Ok(Box::new(core::iter::from_fn(move || {
        if !started {
            started = true;
            file.write("");
        }
        for row in rows.by_ref() {
            if !file.failed {
                let text = file.view.push(row.clone());
                if !text.is_empty() {
                    file.write(&text)
                }
            }
            if tee {
                return Some(row);
            }
            if file.failed {
                break;
            }
        }
        file.flush();
        None
    })))
}
