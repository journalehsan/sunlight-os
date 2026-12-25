use std::fmt;

pub(crate) fn statement_lines(source: &str) -> impl Iterator<Item = (&str, Span)> {
    let mut offset = 0;
    source.split_inclusive('\n').filter_map(move |raw_line| {
        let line = raw_line
            .strip_suffix('\n')
            .map_or(raw_line, |line| line.strip_suffix('\r').unwrap_or(line));
        let body = line.trim_start_matches([' ', '\t']);
        let start = offset + line.len() - body.len();
        offset += raw_line.len();
        (!body.is_empty()).then_some((body, Span::new(start, start + body.len())))
    })
}

/// Half-open UTF-8 byte range in the original BASIC source.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span {
    pub start: usize,
    pub end: usize,
}

impl Span {
    pub(crate) fn new(start: usize, end: usize) -> Self {
        Self { start, end }
    }

    /// Returns the one-based line and Unicode scalar column of the start.
    /// Each tab and combining mark counts as one column.
    pub fn line_column(self, source: &str) -> Option<(usize, usize)> {
        let prefix = source.get(..self.start)?;
        let line = prefix.bytes().filter(|&byte| byte == b'\n').count() + 1;
        let column = prefix.rsplit('\n').next()?.chars().count() + 1;
        Some((line, column))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorKind {
    Syntax,
    Runtime,
    Output,
}

impl fmt::Display for ErrorKind {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Syntax => "syntax error",
            Self::Runtime => "runtime error",
            Self::Output => "output error",
        })
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct Diagnostic {
    pub kind: ErrorKind,
    pub span: Span,
    pub message: String,
}

impl Diagnostic {
    pub(crate) fn new(kind: ErrorKind, span: Span, message: impl Into<String>) -> Self {
        Self {
            kind,
            span,
            message: message.into(),
        }
    }
}
