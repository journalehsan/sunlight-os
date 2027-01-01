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
            "FormattedText" => row
                .get("Value")
                .map(ToString::to_string)
                .unwrap_or_default(),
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
        for row in rows.by_ref() {
            // Let a lazy directory source snapshot names before creating
            // the destination. Authority has already been checked at bind.
            let pass = tee.then(|| row.clone());
            if !file.failed {
                let text = file.view.push(row);
                if !started || !text.is_empty() {
                    file.write(&text);
                    started = true;
                }
            }
            if pass.is_some() {
                return pass;
            }
            if file.failed {
                break;
            }
        }
        if !started {
            started = true;
            file.write("");
        }
        file.flush();
        None
    })))
}

// Both command names select the existing default M2 view. AutoSize and
// Wrap preserve that view's sizing and overflow policy.
pub(super) fn formatted<'a>(
    p: Params<'a>,
    rows: Stream<'a>,
    mut view: Presentation,
    report: impl Fn(Object) + 'a,
) -> Result<Stream<'a>> {
    let keys = aggregate::keys(&p)?;
    Ok(Box::new(
        core::iter::once_with(move || {
            let mut text = String::new();
            'rows: for mut row in rows {
                if !keys.is_empty() {
                    let mut fields = Vec::with_capacity(keys.len());
                    for key in &keys {
                        let Some(field) = row
                            .properties
                            .iter()
                            .find(|f| f.name.eq_ignore_ascii_case(key))
                        else {
                            report(Object::error(
                                "InvalidArgument",
                                "PropertyNotFound",
                                key,
                                &format!("The property '{key}' cannot be found."),
                            ));
                            continue 'rows;
                        };
                        fields.push(field.clone());
                    }
                    row.properties = fields;
                    row.type_name = "Selected.Format".into();
                }
                text.push_str(&view.push(row));
            }
            text.push_str(&view.finish());
            (!text.is_empty())
                .then(|| Object::new("FormattedText", [("Value", Value::String(text))]))
        })
        .flatten(),
    ))
}
