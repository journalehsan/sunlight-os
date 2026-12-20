use core::fmt::{self, Write};
pub struct Text<const N: usize> {
    bytes: [u8; N],
    len: usize,
}
impl<const N: usize> Default for Text<N> {
    fn default() -> Self {
        Self::new()
    }
}
impl<const N: usize> Text<N> {
    pub fn as_str(&self) -> &str {
        core::str::from_utf8(&self.bytes[..self.len]).unwrap_or("")
    }
    pub fn new() -> Self {
        Self {
            bytes: [0; N],
            len: 0,
        }
    }
    pub fn pop(&mut self) {
        if let Some(ch) = self.as_str().chars().next_back() {
            self.len -= ch.len_utf8();
        }
    }
    pub fn clear(&mut self) {
        self.len = 0;
    }
}
impl<const N: usize> Write for Text<N> {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        let end = self.len + text.len();
        self.bytes
            .get_mut(self.len..end)
            .ok_or(fmt::Error)?
            .copy_from_slice(text.as_bytes());
        self.len = end;
        Ok(())
    }
}

pub struct Percent(pub Option<u16>);
impl fmt::Display for Percent {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0 {
            Some(bp) => write!(out, "{}.{}%", bp / 100, bp % 100 / 10),
            None => out.write_str("N/A"),
        }
    }
}
pub struct Bytes(pub Option<u64>);
impl fmt::Display for Bytes {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Some(bytes) = self.0 else {
            return out.write_str("N/A");
        };
        if bytes < 1024 {
            return write!(out, "{bytes} B");
        }
        let (unit, scale) = if bytes >= 1 << 60 {
            ("EiB", 1 << 60)
        } else if bytes >= 1 << 50 {
            ("PiB", 1 << 50)
        } else if bytes >= 1 << 40 {
            ("TiB", 1 << 40)
        } else if bytes >= 1 << 30 {
            ("GiB", 1 << 30)
        } else if bytes >= 1 << 20 {
            ("MiB", 1 << 20)
        } else {
            ("KiB", 1 << 10)
        };
        if unit == "KiB" {
            write!(out, "{} {unit}", bytes / scale)
        } else {
            write!(
                out,
                "{}.{} {unit}",
                bytes / scale,
                (bytes % scale) * 10 / scale
            )
        }
    }
}
pub struct Duration(pub Option<u64>);
impl fmt::Display for Duration {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Some(secs) = self.0 else {
            return out.write_str("N/A");
        };
        if secs >= 86_400 {
            write!(
                out,
                "{}d {:02}:{:02}",
                secs / 86_400,
                secs / 3600 % 24,
                secs / 60 % 60
            )
        } else {
            write!(
                out,
                "{:02}:{:02}:{:02}",
                secs / 3600,
                secs / 60 % 60,
                secs % 60
            )
        }
    }
}

pub fn ratio(value: Option<u64>, total: Option<u64>) -> Option<u16> {
    let (value, total) = value.zip(total)?;
    (total > 0 && value <= total).then(|| (u128::from(value) * 10000 / u128::from(total)) as u16)
}

pub fn active_cells(basis_points: u16, width: u16) -> u16 {
    (u32::from(basis_points.min(10000)) * u32::from(width)).div_ceil(10000) as u16
}
pub struct Meter(pub u16, pub u16, pub bool);
impl fmt::Display for Meter {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        let active = active_cells(self.0, self.1);
        for slot in 0..self.1 {
            out.write_str(if slot < active {
                crate::glyphs::Glyph::Bar.get(self.2)
            } else {
                "-"
            })?;
        }
        Ok(())
    }
}
