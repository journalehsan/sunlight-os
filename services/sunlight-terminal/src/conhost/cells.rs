//! Prism output records are five bytes, independent of pipe read boundaries.
//! Only explicitly tagged title bytes enter the OSC parser.
use super::{swap_rb, Error, OscParser, TerminalCore};

pub const CELL: u8 = 0;
pub const TITLE: u8 = 1;
pub const CLEAR_ROW: u8 = 2;
pub const PROMPT: u8 = 3;
pub const INTERRUPT: u8 = 4;
pub const RESIZE: u8 = 5;
pub const CURSOR: u8 = 6;

pub fn record(tag: u8, value: u32) -> [u8; 5] {
    let [a, b, c, d] = value.to_le_bytes();
    [tag, a, b, c, d]
}

pub struct Decoder {
    pub osc: OscParser,
    partial: [u8; 5],
    used: usize,
    pub interrupts: u64,
    pub prompt_width: u16,
}
impl Default for Decoder {
    fn default() -> Self {
        Self {
            osc: OscParser::new(),
            partial: [0; 5],
            used: 0,
            interrupts: 0,
            prompt_width: 0,
        }
    }
}
impl Decoder {
    pub fn apply(&mut self, grid: &mut TerminalCore, bytes: &[u8]) -> Result<bool, Error> {
        let mut dirty = false;
        for &byte in bytes {
            self.partial[self.used] = byte;
            self.used += 1;
            if self.used < 5 {
                continue;
            }
            self.used = 0;
            let [tag, a, b, c, d] = self.partial;
            match tag {
                CELL => {
                    let ch =
                        char::from_u32(u32::from_le_bytes([a, b, c, 0])).ok_or(Error::Transport)?;
                    grid.write_console_cell(ch, swap_rb(d));
                    dirty = true;
                }
                TITLE => self.osc.feed_title(&[a]),
                CURSOR => {
                    grid.set_console_cursor(u16::from_le_bytes([a, b]), u16::from_le_bytes([c, d]));
                    dirty = true;
                }
                CLEAR_ROW => {
                    grid.clear_console_prompt(u16::from_le_bytes([a, b]) as usize);
                    dirty = true;
                }
                RESIZE => {
                    let cols = u16::from_le_bytes([a, b]);
                    let rows = u16::from_le_bytes([c, d]);
                    super::validate(cols, rows)?;
                    if !grid.resize_console(cols.into(), rows.into()) {
                        return Err(Error::Resize);
                    }
                    dirty = true;
                }
                PROMPT => self.prompt_width = u16::from_le_bytes([a, b]),
                INTERRUPT => self.interrupts += 1,
                _ => return Err(Error::Transport),
            }
        }
        Ok(dirty)
    }
}
