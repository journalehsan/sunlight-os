//! Fixed-cell clients retain the grid, cursor and attributes. Only an
//! uninterrupted span of equal-style Arabic-script cells may share ink.
use super::alloc::{string::String, sync::Arc};
use super::{FontCache, Line};
use spin::Mutex;
use unicode_script::{Script, UnicodeScript};

static CACHE: Mutex<Option<FontCache<'static>>> = Mutex::new(None);

pub fn arabic_cell(ch: char) -> bool {
    !ch.is_ascii() && ch.script() == Script::Arabic
}

pub struct GridRun {
    line: Arc<Line>,
    pixels: u8,
    pub cells: usize,
    width: u32,
    height: u32,
}

impl GridRun {
    /// The iterator must end at a row, cursor, attribute or selection boundary.
    pub fn shape(
        cells: impl Iterator<Item = (char, Option<char>)>,
        cell_width: u32,
        height: u32,
        pixels: u8,
    ) -> Option<Self> {
        let mut text = String::new();
        let mut count = 0;
        for (ch, mark) in cells.take(512) {
            if !arabic_cell(ch) {
                break;
            }
            text.push(ch);
            if let Some(mark) = mark {
                text.push(mark);
            }
            count += 1;
        }
        if count == 0 || cell_width == 0 || height == 0 {
            return None;
        }
        let width = cell_width.checked_mul(count as u32)?;
        let mut guard = CACHE.lock();
        let cache = guard.get_or_insert_with(|| {
            FontCache::new(&[include_bytes!(
                "../../../sunlight-clipman/fonts/NotoNaskhArabic-Regular.ttf"
            )])
            .expect("bundled grid font")
        });
        let mut pixels = pixels.min(96);
        let mut line = cache.line(&text, pixels, 0)?;
        if line.width > width as f32 {
            pixels = ((pixels as f32 * width as f32 / line.width) as u8).max(1);
            line = cache.line(&text, pixels, 0)?;
        }
        if line.glyphs.iter().any(|g| g.id == 0) {
            return None;
        }
        Some(Self {
            line,
            pixels,
            cells: count,
            width,
            height,
        })
    }

    /// Emit coverage only inside the allocated cells. Never hold the cache
    /// lock while calling a framebuffer or canvas implementation.
    pub fn paint(&self, mut blend: impl FnMut(u32, u32, u8)) {
        let origin = (self.width as f32 - self.line.width) * 0.5;
        let baseline = (self.height as i32 + i32::from(self.pixels) / 2) / 2;
        for glyph in &self.line.glyphs {
            let mask = CACHE
                .lock()
                .as_mut()
                .and_then(|cache| cache.mask(0, glyph.id, self.pixels));
            let Some(mask) = mask else { continue };
            let (m, alpha) = &*mask;
            let left = (origin + glyph.x + 0.5) as i32 + m.xmin;
            let top = baseline - glyph.y_offset_up as i32 - m.ymin - m.height as i32;
            for (i, &coverage) in alpha.iter().enumerate() {
                if coverage == 0 {
                    continue;
                }
                let x = (left + (i % m.width) as i32) as u32;
                let y = (top + (i / m.width) as i32) as u32;
                if x < self.width && y < self.height {
                    blend(x, y, coverage);
                }
            }
        }
    }
}

/// The same edge-to-edge separator for both terminal surfaces.
pub fn powerline(glyph: char, width: u32, height: u32, mut line: impl FnMut(u32, u32, u32)) {
    if height > 1 {
        let radius = (height - 1).div_ceil(2);
        let middle = (height - 1) / 2;
        for row in 0..height {
            let distance = row.abs_diff(middle).min(row.abs_diff(radius));
            let count = 1 + (width.saturating_sub(1) * (radius - distance)) / radius;
            let left = if glyph == '\u{e0b0}' {
                0
            } else {
                width - count
            };
            line(left, row, count);
        }
    }
}
