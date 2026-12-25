use crate::{expression, source::statement_lines, vm, Diagnostic, ErrorKind, Span};

/// Host operation available to an explicitly invoked handler.
pub trait LabelHost {
    fn set_label_text(&mut self, widget_id: &str, text: &str) -> Result<(), String>;
}

#[derive(Debug)]
pub struct Handlers(Vec<(String, Handler)>);

#[derive(Debug)]
pub struct Handler {
    pub(super) widget_id: String,
    pub(super) widget_span: Span,
    pub(super) expression: expression::Expr,
}

impl Handlers {
    pub fn get(&self, name: &str) -> Option<&Handler> {
        self.0.iter().find_map(|(candidate, handler)| {
            candidate.eq_ignore_ascii_case(name).then_some(handler)
        })
    }
}

impl Handler {
    pub fn run(&self, host: &mut impl LabelHost) -> Result<(), Diagnostic> {
        vm::run_handler(self, host)
    }
}

/// Parses opt-in handler source. Each SUB contains exactly one SETLABEL.
pub fn parse_handlers(source: &str) -> Result<Handlers, Diagnostic> {
    let mut lines = statement_lines(source);
    let eof = Span::new(source.len(), source.len());
    let mut handlers = Handlers(Vec::new());
    while let Some((header, span)) = lines.next() {
        let Some(name) = after_keyword(header, "SUB").filter(|name| identifier(name)) else {
            return Err(syntax(span, "Expected SUB followed by a handler name."));
        };
        if handlers.get(name).is_some() {
            return Err(syntax(span, format!("Duplicate handler '{name}'.")));
        }

        let (body, body_span) = lines.next().unwrap_or(("", eof));
        let Some((target, expression)) =
            after_keyword(body, "SETLABEL").and_then(|args| args.split_once(','))
        else {
            return Err(syntax(
                body_span,
                "Expected SETLABEL widget_id, expression.",
            ));
        };
        let widget_id = target.trim_end_matches([' ', '\t']);
        let target_start = body_span.end - (target.len() + 1 + expression.len());
        let widget_span = Span::new(target_start, target_start + widget_id.len());
        if !identifier(widget_id) {
            return Err(syntax(widget_span, "Expected a label widget ID."));
        }
        let expression = expression::parse(expression, body_span.end - expression.len())?;
        let (end, end_span) = lines.next().unwrap_or(("", eof));
        if !after_keyword(end, "END").is_some_and(|keyword| keyword.eq_ignore_ascii_case("SUB")) {
            return Err(syntax(end_span, "Expected END SUB."));
        }
        handlers.0.push((
            name.to_owned(),
            Handler {
                widget_id: widget_id.to_owned(),
                widget_span,
                expression,
            },
        ));
    }
    Ok(handlers)
}

fn after_keyword<'a>(line: &'a str, keyword: &str) -> Option<&'a str> {
    let (word, rest) = line.split_once([' ', '\t'])?;
    word.eq_ignore_ascii_case(keyword)
        .then(|| rest.trim_matches([' ', '\t']))
}

fn identifier(value: &str) -> bool {
    let mut bytes = value.bytes();
    matches!(bytes.next(), Some(b'a'..=b'z' | b'A'..=b'Z' | b'_'))
        && bytes.all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
}

fn syntax(span: Span, message: impl Into<String>) -> Diagnostic {
    Diagnostic::new(ErrorKind::Syntax, span, message)
}
