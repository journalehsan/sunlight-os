use super::object::PipelineObject;
use alloc::{
    string::{String, ToString},
    vec::Vec,
};
use sunlight_tui::width::{cells, prefix};

// TerminalGrid advances per scalar, including both characters of lam-alef.
fn visible(s: &str) -> usize {
    s.chars().map(|c| cells(c.encode_utf8(&mut [0; 4]))).sum()
}

pub fn table(rows: &[PipelineObject], width: usize) -> String {
    render(rows, width, false, true)
}
pub fn stream_row(row: &PipelineObject, width: usize, header: bool) -> String {
    render(core::slice::from_ref(row), width, true, header)
}
fn render(rows: &[PipelineObject], width: usize, stream: bool, header: bool) -> String {
    let Some(first) = rows.first() else {
        return String::new();
    };
    let fields: Vec<_> = first.properties.iter().map(|p| p.name).collect();
    let mut columns: &[&str] = match first.type_name.trim_start_matches("Selected.") {
        "GenericMeasureInfo" | "ErrorRecord" => &fields,
        "FileInfo" if fields.len() == 8 => &["Name", "Length", "LastWriteTime"],
        "DirectoryInfo" if fields.len() == 5 => &["Name", "LastWriteTime"],
        _ if first.type_name.starts_with("Selected.") && !fields.is_empty() => &fields,

        _ => &["Name"],
    };
    if rows.iter().any(|r| r.type_name != first.type_name) {
        columns = &["Name"]
    }
    let mut widths: Vec<_> = columns.iter().map(|c| cells(c)).collect();
    let data: Vec<Vec<_>> = rows
        .iter()
        .map(|r| {
            columns
                .iter()
                .zip(&mut widths)
                .map(|(c, w)| {
                    let s = r
                        .get(c)
                        .map(ToString::to_string)
                        .unwrap_or_default()
                        .replace(char::is_control, "�");
                    *w = (*w).max(visible(&s));
                    s
                })
                .collect()
        })
        .collect();
    if stream {
        for (w, c) in widths.iter_mut().zip(columns) {
            *w = match *c {
                "Name" => width,
                "Length" => 12,
                "LastWriteTime" => 16,
                _ => *w,
            };
        }
    }
    // Keep complete numeric and date fields when possible. Drop trailing columns
    // when even a one-cell name no longer fits.
    while widths.len() > 1 && widths.iter().skip(1).sum::<usize>() + widths.len() > width {
        widths.pop();
    }
    widths[0] = widths[0]
        .min(width.saturating_sub(widths.iter().skip(1).sum::<usize>() + widths.len() - 1));
    let mut out = String::from(if header { "\n" } else { "" });
    let mut line = |fields: &[String]| {
        for (i, (s, w)) in fields.iter().zip(&widths).enumerate() {
            if i > 0 {
                out.push(' ')
            }
            let truncated = visible(s) > *w;
            let text = if truncated {
                prefix(s, w.saturating_sub(1))
            } else {
                s
            };
            let suffix = if truncated && *w > 0 { "…" } else { "" };
            let padding = " ".repeat(w.saturating_sub(visible(text) + cells(suffix)));
            let right = columns[i] == "Length";
            if right {
                out.push_str(&padding)
            }
            out.push_str(text);
            out.push_str(suffix);
            if !right {
                out.push_str(&padding)
            }
        }
        out.truncate(out.trim_end_matches(' ').len());
        out.push('\n');
    };
    if header {
        line(&columns.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        line(
            &columns
                .iter()
                .map(|s| "-".repeat(s.len()))
                .collect::<Vec<_>>(),
        );
    }
    for row in data {
        line(&row)
    }
    if !stream {
        out.push('\n');
    }
    out
}
