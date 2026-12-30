use super::object::PipelineObject;
use alloc::{
    string::{String, ToString},
    vec::Vec,
};
use core::fmt::Write;
use sunlight_tui::width::{cells, Align, Field};

pub fn table(rows: &[PipelineObject], width: usize) -> String {
    let Some(first) = rows.first() else {
        return String::new();
    };
    let mut columns: &[&str] = match first.type_name {
        "FileInfo" => &["Name", "Length", "LastWriteTime"],
        "DirectoryInfo" => &["Name", "LastWriteTime"],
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
                    *w = (*w).max(cells(&s));
                    s
                })
                .collect()
        })
        .collect();
    // Keep complete numeric and date fields when possible. Drop trailing columns
    // when even a one-cell name no longer fits.
    while widths.len() > 1 && widths.iter().skip(1).sum::<usize>() + widths.len() > width {
        widths.pop();
    }
    widths[0] = widths[0]
        .min(width.saturating_sub(widths.iter().skip(1).sum::<usize>() + widths.len() - 1));
    let mut out = String::from("\n");
    let mut line = |fields: &[String]| {
        for (i, (s, w)) in fields.iter().zip(&widths).enumerate() {
            if i > 0 {
                out.push(' ')
            }
            let align = if columns[i] == "Length" {
                Align::Right
            } else {
                Align::Left
            };
            let _ = write!(out, "{}", Field(s, *w, align, "…"));
        }
        out.truncate(out.trim_end_matches(' ').len());
        out.push('\n');
    };
    line(&columns.iter().map(|s| s.to_string()).collect::<Vec<_>>());
    line(
        &columns
            .iter()
            .map(|s| "-".repeat(s.len()))
            .collect::<Vec<_>>(),
    );
    for row in data {
        line(&row)
    }
    out.push('\n');
    out
}
