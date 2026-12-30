use alloc::{
    format,
    string::{String, ToString},
};
use serde_json::Value;

pub const DEFAULT: &str = include_str!("../../themes/sunlight.json");

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Color {
    ansi: u8,
    index: Option<u8>,
    rgb: Option<[u8; 3]>,
}

impl Color {
    fn parse(value: &Value) -> Option<Self> {
        let byte = |v: &Value| u8::try_from(v.as_u64()?).ok();
        let ansi = byte(value.get("ansi")?)?;
        if ansi > 15 {
            return None;
        }
        let index = match value.get("index") {
            Some(v) => Some(byte(v)?),
            None => None,
        };
        let rgb = match value.get("rgb") {
            Some(v) => {
                let hex = v.as_str()?.strip_prefix('#')?;
                if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
                    return None;
                }
                let [_, r, g, b] = u32::from_str_radix(hex, 16).ok()?.to_be_bytes();
                Some([r, g, b])
            }
            None => None,
        };
        Some(Self { ansi, index, rgb })
    }

    pub(super) fn sgr(self, bg: bool, rgb: bool, indexed: bool) -> String {
        let base = if bg { 48 } else { 38 };
        if rgb {
            if let Some([r, g, b]) = self.rgb {
                return format!("{base};2;{r};{g};{b}");
            }
        }
        if rgb || indexed {
            if let Some(i) = self.index {
                return format!("{base};5;{i}");
            }
        }
        (base - 8 + self.ansi % 8 + 60 * (self.ansi / 8)).to_string()
    }
}

#[derive(Debug, PartialEq)]
pub struct Palette {
    pub(super) backgrounds: [Color; 3],
    pub(super) separators: [Color; 3],
    pub(super) segment: Color,
    pub(super) error: Color,
    pub(super) success: Color,
    pub(super) clock: Color,
    pub(super) dim: Color,
    pub(super) cursor: Color,
}

impl Default for Palette {
    fn default() -> Self {
        Self::parse(DEFAULT.as_bytes()).expect("bundled Sunrise palette")
    }
}

impl Palette {
    pub fn parse(bytes: &[u8]) -> Option<Self> {
        let doc: Value = serde_json::from_slice(bytes).ok()?;
        let slot = |key: &str| {
            Color::parse(
                doc.get("palette")?
                    .get(doc.get("slots")?.get(key)?.as_str()?)?,
            )
        };
        Some(Self {
            backgrounds: [slot("logo_bg")?, slot("user_bg")?, slot("cwd_bg")?],
            separators: [
                slot("logo_separator")?,
                slot("user_separator")?,
                slot("cwd_separator")?,
            ],
            segment: slot("segment_fg")?,
            error: slot("error_fg")?,
            success: slot("success_fg")?,
            clock: slot("clock")?,
            dim: slot("dim")?,
            cursor: slot("cursor")?,
        })
    }
}

impl Palette {
    pub fn load(mut read: impl FnMut(&mut [u8]) -> Option<usize>) -> Self {
        let mut data = alloc::vec![0;8193];
        let mut used = 0;
        while used < data.len() {
            match read(&mut data[used..]) {
                Some(0) => return Self::parse(&data[..used]).unwrap_or_default(),
                Some(n) => used += n,
                None => break,
            }
        }
        Self::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::prompt::layout_with_palette;
    use std::io::Read;

    fn load(mut bytes: &[u8]) -> Palette {
        Palette::load(|buf| bytes.read(&mut buf[..1]).ok())
    }

    #[test]
    fn fallback_preserves_stream_and_status() {
        let expected="\x1b[30;48;2;255;228;128m * \x1b[38;2;255;228;128;48;2;255;184;48m>\x1b[30;48;2;255;184;48m me \x1b[38;2;255;184;48;48;2;255;132;36m>\x1b[30;48;2;255;132;36m / \x1b[0;38;2;255;132;36m>\x1b[0m \x1b[91m!7\x1b[0m \x1b[93m12:34\x1b[0m\r\n\x1b[1;33m>\x1b[0m ";
        for palette in [
            Palette::load(|_| None),
            load(b"{"),
            load(DEFAULT.replace("#ffb830", "bad").as_bytes()),
            load(DEFAULT.replace("214", "256").as_bytes()),
            load(
                DEFAULT
                    .replace("amber\", \"cwd_bg", "missing\", \"cwd_bg")
                    .as_bytes(),
            ),
        ] {
            assert_eq!(
                layout_with_palette(
                    "s\ta*\tume\td/\te!7\tt12:34\ti>",
                    80,
                    false,
                    true,
                    false,
                    &palette
                )
                .0,
                expected
            );
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn edited_user_color_over_pty() {
        use std::{fs::File, io::Write, os::fd::FromRawFd};
        unsafe extern "C" {
            fn openpty(
                master: *mut i32,
                slave: *mut i32,
                name: *mut u8,
                term: *const (),
                size: *const (),
            ) -> i32;
        }
        let (mut master, mut slave) = (-1, -1);
        // SAFETY: openpty initializes two owned fds on success. No optional outputs.
        let (mut rx, mut tx) = unsafe {
            assert_eq!(
                openpty(
                    &mut master,
                    &mut slave,
                    core::ptr::null_mut(),
                    core::ptr::null(),
                    core::ptr::null()
                ),
                0
            );
            (File::from_raw_fd(master), File::from_raw_fd(slave))
        };
        let json = DEFAULT
            .replace("#ffb830", "#010203")
            .replace("\"slots\":", "\"extra\":true,\"slots\":");
        let p = load(json.as_bytes());
        let output = layout_with_palette("s\tume", 80, false, true, false, &p).0;
        tx.write_all(output.as_bytes()).unwrap();
        let mut buf = [0; 128];
        let n = rx.read(&mut buf).unwrap();
        assert!(buf[..n].starts_with(b"\x1b[30;48;2;1;2;3m me "));
        assert!(layout_with_palette("s\tume", 80, false, false, true, &p)
            .0
            .contains("48;5;214"));
    }
}

/// A terminal theme extends the prompt palette with all ANSI entries.
#[derive(Debug, PartialEq)]
pub struct TerminalPalette {
    pub ansi: [u32; 16],
    pub selection: u32,
    pub cursor: u32,
    pub prompt: Palette,
}
impl TerminalPalette {
    pub fn parse(data: &[u8]) -> Option<Self> {
        let prompt = Palette::parse(data)?;
        let doc: Value = serde_json::from_slice(data).ok()?;
        let colors = doc.get("palette")?;
        let rgb = |key: &str| {
            let [r, g, b] = Color::parse(colors.get(key)?)?.rgb?;
            Some(u32::from_be_bytes([255, r, g, b]))
        };
        let mut ansi = [0; 16];
        for (i, color) in ansi.iter_mut().enumerate() {
            let key = format!("ansi{i}");
            if Color::parse(colors.get(&key)?)?.ansi != i as u8 {
                return None;
            }
            *color = rgb(&key)?;
        }
        let selection = rgb(doc.get("slots")?.get("selection")?.as_str()?)?;
        let cursor = rgb(doc.get("slots")?.get("cursor")?.as_str()?)?;
        Some(Self {
            ansi,
            selection,
            cursor,
            prompt,
        })
    }
    pub fn moonlight(data: &[u8]) -> Self {
        Self::parse(data).unwrap_or_else(|| {
            Self::parse(include_bytes!("../../themes/moonlight.json")).expect("bundled Moonlight")
        })
    }
}

impl Palette {
    /// ANSI foreground and background for a structured prompt segment.
    pub fn segment_colors(&self, key: char) -> (u8, u8) {
        match key {
            'a' | 'u' | 'd' => (
                self.segment.ansi,
                self.backgrounds[match key {
                    'a' => 0,
                    'u' => 1,
                    _ => 2,
                }]
                .ansi,
            ),
            _ => (
                match key {
                    'e' | 'r' => self.error,
                    'k' => self.success,
                    't' => self.clock,
                    'i' => self.cursor,
                    _ => self.dim,
                }
                .ansi,
                0,
            ),
        }
    }
}
