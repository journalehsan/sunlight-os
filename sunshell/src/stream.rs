//! Interactive PTY editing. Never receive password bytes or foreground input.
use alloc::{collections::VecDeque, string::String, vec::Vec};
use core::fmt::Write;
use sunlight_tui::width::cells;

#[derive(Default)]
pub struct Editor {
    history: VecDeque<String>,
    draft: String,
    browsing: Option<usize>,
    cursor: usize,
    escape: Vec<u8>,
    pending: Vec<u8>,
}

impl Editor {
    pub fn finish(&mut self, line: &str) {
        if !line.trim().is_empty() && self.history.back().map(String::as_str) != Some(line) {
            if self.history.len() == 64 {
                self.history.pop_front();
            }
            self.history.push_back(line.into());
        }
        self.browsing = None;
        self.draft.clear();
        self.cursor = 0;
        self.escape.clear();
        self.pending.clear();
    }

    pub fn edit(
        &mut self,
        byte: u8,
        buf: &mut [u8],
        len: &mut usize,
        complete: impl FnOnce(&str) -> Option<String>,
    ) -> String {
        let mut line = String::from(core::str::from_utf8(&buf[..*len]).unwrap_or(""));
        let old = self.cursor;
        let mut out = String::new();
        let key = if !self.escape.is_empty() || byte == 27 {
            self.escape.push(byte);
            if self.escape.len() < 12
                && (self.escape.len() == 1
                    || self.escape == b"\x1b["
                    || self.escape == b"\x1bO"
                    || byte.is_ascii_digit())
            {
                return out;
            }
            let key = match &self.escape[..] {
                b"\x1b[A" => 16,
                b"\x1b[B" => 14,
                b"\x1b[C" => 6,
                b"\x1b[D" => 2,
                b"\x1b[H" | b"\x1bOH" => 1,
                b"\x1b[F" | b"\x1bOF" => 5,
                b"\x1b[3~" => 4,
                _ => 0,
            };
            self.escape.clear();
            key
        } else {
            byte
        };
        let before = line.clone();
        match key {
            16 | 14 => {
                let index = self.browsing.unwrap_or(self.history.len());
                if index == self.history.len() {
                    self.draft.clone_from(&line)
                }
                let next = if key == 16 {
                    index.saturating_sub(1)
                } else {
                    (index + 1).min(self.history.len())
                };
                self.browsing = (next < self.history.len()).then_some(next);
                line.clone_from(self.history.get(next).unwrap_or(&self.draft));
                self.cursor = line.len();
            }
            1 => self.cursor = 0,
            5 => self.cursor = line.len(),
            2 | 8 if old > 0 => {
                self.cursor = line.floor_char_boundary(old - 1);
                if key == 8 {
                    line.remove(self.cursor);
                }
            }
            4 | 6 if old < line.len() => {
                if key == 4 {
                    line.remove(old);
                } else {
                    self.cursor = line.ceil_char_boundary(old + 1);
                }
            }
            9 => {
                if let Some(s) = complete(&line[..old]).filter(|s| {
                    s.len() + line.len() <= buf.len() && !s.chars().any(char::is_control)
                }) {
                    line.insert_str(old, &s);
                    self.cursor += s.len();
                }
            }
            32..=126 | 128..=255 => {
                self.pending.push(key);
                match core::str::from_utf8(&self.pending) {
                    Ok(s)
                        if self.pending.len() + line.len() <= buf.len()
                            && !s.chars().any(char::is_control) =>
                    {
                        line.insert_str(old, s);
                        self.cursor += s.len();
                    }
                    Err(e) if e.error_len().is_none() => return out,
                    _ => {}
                }
                self.pending.clear();
            }
            _ => return out,
        }
        let start = before
            .chars()
            .zip(line.chars())
            .take_while(|(a, b)| a == b)
            .map(|(c, _)| c.len_utf8())
            .sum::<usize>()
            .min(old)
            .min(self.cursor);
        let back = cells(&before[start..old]);
        if back > 0 {
            let _ = write!(out, "\x1b[{back}D");
        }
        if before == line {
            out.push_str(&line[start..self.cursor]);
        } else {
            out.push_str(&line[start..]);
            if before.len() > start {
                out.push_str("\x1b[K");
            }
            let tail = cells(&line[self.cursor..]);
            if tail > 0 {
                let _ = write!(out, "\x1b[{tail}D");
            }
            *len = line.len();
            buf[..*len].copy_from_slice(line.as_bytes());
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stream_editing() {
        let mut e = Editor::default();
        let mut b = [0; 256];
        let mut n = 0;
        for (input, expected) in [
            ("pd\x1b[Dw", "pwd"),
            ("x\x1b[A", "pwd"),
            ("\x1b[B", "x"),
            ("\x08é\x08p\t", "pwd"),
            ("\x01\x1b[3~", "wd"),
        ] {
            for byte in input.bytes() {
                e.edit(byte, &mut b, &mut n, |s| (s == "p").then(|| "wd".into()));
            }
            assert_eq!(&b[..n], expected.as_bytes());
            if e.history.is_empty() {
                e.finish(expected);
                n = 0;
            }
        }
    }
}
