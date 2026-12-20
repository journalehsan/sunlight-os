use core::fmt::{self, Write};
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

pub fn cells(text: &str) -> usize {
    UnicodeWidthStr::width(text)
}
pub fn prefix(text: &str, mut available: usize) -> &str {
    for (offset, cluster) in text.grapheme_indices(true) {
        let Some(rest) = available.checked_sub(cells(cluster)) else {
            return &text[..offset];
        };
        available = rest;
    }
    text
}
pub enum Align {
    Left,
    Right,
    Center,
}
pub struct Field<'a>(pub &'a str, pub usize, pub Align, pub &'a str);
impl fmt::Display for Field<'_> {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        let suffix = if cells(self.0) > self.1 {
            prefix(self.3, self.1)
        } else {
            ""
        };
        let text = prefix(self.0, self.1 - cells(suffix));
        let extra = self.1.saturating_sub(cells(text) + cells(suffix));
        let left = match self.2 {
            Align::Left => 0,
            Align::Right => extra,
            Align::Center => extra / 2,
        };
        for _ in 0..left {
            out.write_char(' ')?
        }
        out.write_str(text)?;
        out.write_str(suffix)?;
        for _ in left..extra {
            out.write_char(' ')?
        }
        Ok(())
    }
}
