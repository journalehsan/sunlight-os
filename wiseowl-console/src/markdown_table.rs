//! Pipe table parsing for the conversation transcript.

use alloc::{string::String, vec::Vec};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
    Right,
}

pub const MAX_COLUMNS: usize = 12;

/// Split unescaped pipes outside inline code. A lone pipe is not a table.
pub fn cells(line: &str) -> Option<Vec<String>> {
    let line = line.trim();
    if ["```", "# ", "- ", "* "]
        .iter()
        .any(|prefix| line.starts_with(prefix))
    {
        return None;
    }
    let line = line.strip_prefix('|').unwrap_or(line);
    let mut cells = Vec::new();
    let mut cell = String::new();
    let mut chars = line.char_indices().peekable();
    let mut code = false;
    let mut trailing = false;
    while let Some((i, ch)) = chars.next() {
        trailing = false;
        match ch {
            '\\' if chars.peek().is_some_and(|(_, next)| *next == '|') => {
                chars.next();
                cell.push('|');
            }
            '`' if code || line[i + 1..].contains('`') => {
                code = !code;
                cell.push(ch);
            }
            '|' if !code => {
                cells.push(String::from(cell.trim()));
                cell.clear();
                trailing = true;
                if cells.len() > MAX_COLUMNS {
                    return None;
                }
            }
            ch => cell.push(ch),
        }
    }
    if !trailing {
        cells.push(String::from(cell.trim()));
    }
    (2..=MAX_COLUMNS).contains(&cells.len()).then_some(cells)
}

pub fn alignment(line: &str) -> Option<Vec<Align>> {
    cells(line)?
        .iter()
        .map(|cell| {
            let dashes = cell.trim_start_matches(':').trim_end_matches(':');
            if dashes.len() < 3
                || !dashes.bytes().all(|b| b == b'-')
                || cell.len() - dashes.len() > 2
                || cell.starts_with("::")
                || cell.ends_with("::")
            {
                return None;
            }
            Some(match (cell.starts_with(':'), cell.ends_with(':')) {
                (true, true) => Align::Center,
                (_, true) => Align::Right,
                _ => Align::Left,
            })
        })
        .collect()
}
