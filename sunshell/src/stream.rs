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
    columns: usize,
    prompt_cells: usize,
}

impl Editor {
    pub fn layout(&mut self, columns: usize, prompt_cells: usize) {
        self.columns = columns;
        self.prompt_cells = prompt_cells;
    }

    pub fn cursor(&self) -> usize {
        self.cursor
    }

    /// The framebuffer console has no shell filesystem authority. Its
    /// completion source is limited to this session's own history.
    pub fn history_suffix(&self, line: &str) -> Option<String> {
        if line.is_empty() {
            return None;
        }
        self.history.iter().rev().find_map(|s| {
            s.strip_prefix(line)
                .filter(|s| !s.is_empty())
                .map(String::from)
        })
    }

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
                b"\x1b[A" | b"\x1bOA" => 16,
                b"\x1b[B" | b"\x1bOB" => 14,
                b"\x1b[C" | b"\x1bOC" => 6,
                b"\x1b[D" | b"\x1bOD" => 2,
                b"\x1b[H" | b"\x1bOH" | b"\x1b[1~" | b"\x1b[7~" => 1,
                b"\x1b[F" | b"\x1bOF" | b"\x1b[4~" | b"\x1b[8~" => 5,
                b"\x1b[3~" => 4,
                _ => 0,
            };
            self.escape.clear();
            key
        } else {
            byte
        };
        if key.is_ascii_control() {
            self.pending.clear();
        }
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
        let width = self.columns;
        let prompt = self.prompt_cells;
        if width > prompt && prompt + cells(&before).max(cells(&line)) >= width {
            // Repaint from the first input cell. Pad removed rows and force
            // delayed right-margin wrap before moving back to the caret.
            let previous = prompt + cells(&before[..old]);
            let target = prompt + cells(&line[..self.cursor]);
            let end = prompt + cells(&line).max(cells(&before));
            let position = |out: &mut String, up: usize, col: usize| {
                out.push('\r');
                if up != 0 {
                    let _ = write!(out, "\x1b[{up}A");
                }
                if col != 0 {
                    let _ = write!(out, "\x1b[{col}C");
                }
            };
            position(&mut out, previous / width, prompt);
            out.push_str(&line);
            for _ in 0..end - prompt - cells(&line) {
                out.push(' ');
            }
            if end % width == 0 {
                out.push(' ');
            }
            position(&mut out, end / width - target / width, target % width);
            *len = line.len();
            buf[..*len].copy_from_slice(line.as_bytes());
            return out;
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
    fn wrapped_history_and_application_arrows() {
        let mut editor = Editor::default();
        editor.layout(8, 3);
        let mut buf = [0; 64];
        let mut len = 0;
        let mut feedback = String::new();
        for b in b"abcde\x1bOH\x1bOC\x1b[3~\x1b[4~x" {
            feedback.push_str(&editor.edit(*b, &mut buf, &mut len, |_| None));
        }
        assert_eq!(&buf[..len], b"acdex");
        assert!(feedback.contains("\x1b[1A"));
        editor.finish("acdex");
        assert_eq!(editor.history_suffix("ac").as_deref(), Some("dex"));
        assert!(Editor::default().history_suffix("ac").is_none());
    }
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
