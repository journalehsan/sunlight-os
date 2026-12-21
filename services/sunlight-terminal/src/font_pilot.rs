use sun_font::advanced::FontCache;
use sunlight_ui::{Canvas, Color};

const REGULAR: &[u8] = include_bytes!("../../../docs/fonts/FiraCode/ttf/FiraCode-Regular.ttf");
const BOLD: &[u8] = include_bytes!("../../../docs/fonts/FiraCode/ttf/FiraCode-Bold.ttf");

const SYMBOLS: &[u8] = include_bytes!("../../../assets/fonts/Material-Icons/TerminalSubset.ttf");

pub struct PilotFont {
    cache: FontCache<'static>,
    pub(super) pixels: u8,
    baseline: i32,
    pub columns_px: u32,
    pub rows_px: u32,
}

impl PilotFont {
    pub fn new(pixels: u8) -> Option<Self> {
        Self::load(pixels, false)
    }

    pub fn load(pixels: u8, symbols: bool) -> Option<Self> {
        if !matches!(pixels, 12 | 14 | 16 | 18) {
            return None;
        }
        let faces = [REGULAR, BOLD, SYMBOLS];
        let cache = FontCache::with_mask_capacity(&faces[..if symbols { 3 } else { 2 }], 256)?;
        let face = &cache.faces()[0];
        let em = face.metadata().0;
        let scale_up = |units| (i32::from(units) * i32::from(pixels) + em - 1) / em;
        let (ascent, descent) = face.vertical_metrics();
        let ascent = scale_up(ascent);
        let height = ascent + scale_up(-descent);
        let rows_px = height.max(20);
        let columns_px = scale_up(face.horizontal_advance(face.glyph_id('M')?)? as i16);
        Some(Self {
            cache,
            pixels,
            baseline: ascent + (rows_px - height) / 2,
            columns_px: columns_px as u32,
            rows_px: rows_px as u32,
        })
    }

    pub fn symbols(&self) -> bool {
        self.cache.faces().len() == 3
    }

    pub fn paint(
        &mut self,
        canvas: &mut Canvas,
        glyph: char,
        mark: Option<char>,
        bold: bool,
        color: Color,
    ) -> bool {
        let face_index = usize::from(bold);
        let face = &self.cache.faces()[face_index];
        let Some(glyph_id) = face.glyph_id(glyph) else {
            let Some(id) = self
                .cache
                .faces()
                .get(2)
                .and_then(|face| face.glyph_id(glyph))
            else {
                return false;
            };
            let Some(mask) = self.cache.mask(2, id, self.columns_px as u8) else {
                return false;
            };
            let (metrics, alpha) = &*mask;
            let left = (self.columns_px as i32 - metrics.width as i32) / 2;
            let top = self.baseline - (self.columns_px as i32 + metrics.height as i32) / 2;
            Self::blend(canvas, color, left, top, metrics.width, alpha);
            return true;
        };
        let mark = mark.and_then(|scalar| face.glyph_id(scalar));
        let advance = i32::from(face.horizontal_advance(glyph_id).unwrap_or(0));
        let em = face.metadata().0;
        let advance = (advance * i32::from(self.pixels) + em / 2) / em;
        let origin = (canvas.width as i32 - advance) / 2;
        self.mask(canvas, face_index, glyph_id, origin, color);
        if let Some(mark) = mark {
            self.mask(canvas, face_index, mark, origin + advance, color);
        }
        true
    }

    fn mask(&mut self, canvas: &mut Canvas, face: usize, glyph: u16, x: i32, color: Color) {
        let Some(mask) = self.cache.mask(face, glyph, self.pixels) else {
            return;
        };
        let (metrics, alpha) = &*mask;
        let left = x + metrics.xmin;
        let top = self.baseline - metrics.ymin - metrics.height as i32;
        Self::blend(canvas, color, left, top, metrics.width, alpha);
    }

    fn blend(canvas: &mut Canvas, color: Color, left: i32, top: i32, width: usize, alpha: &[u8]) {
        for (row, samples) in alpha.chunks(width.max(1)).enumerate() {
            for (column, &coverage) in samples.iter().enumerate() {
                if coverage != 0 {
                    blend_opaque_pixel(
                        canvas,
                        left + column as i32,
                        top + row as i32,
                        color,
                        coverage,
                    );
                }
            }
        }
    }

    pub fn stats(&self) -> sun_font::advanced::Stats {
        self.cache.stats().1
    }
}

fn blend_opaque_pixel(canvas: &mut Canvas, x: i32, y: i32, color: Color, coverage: u8) {
    if x < 0 || y < 0 || x >= canvas.width as i32 || y >= canvas.height as i32 {
        return;
    }
    let pixel = &mut canvas.pixels[y as usize * canvas.stride as usize + x as usize];
    let source = u32::from(coverage);
    let inverse = 255 - source;
    let channel = |shift: u32| -> u32 {
        (((color.0 >> shift) & 255) * source + ((*pixel >> shift) & 255) * inverse + 127) / 255
    };
    *pixel = 0xff000000 | (channel(16) << 16) | (channel(8) << 8) | channel(0);
}

pub fn paint_geometry(canvas: &mut Canvas, glyph: char, color: Color) -> bool {
    use sunlight_ui::Rect;
    let (width, height) = (canvas.width, canvas.height);
    let rect = match glyph {
        '▁'..='▇' => {
            let count = height * (glyph as u32 - '▁' as u32 + 1) / 8;
            Rect::new(0, (height - count) as i32, width, count)
        }
        '▉'..='▏' => {
            let count = (width * ('▏' as u32 - glyph as u32 + 1) / 8).max(1);
            Rect::new(0, 0, count, height)
        }
        '▔' => Rect::new(0, 0, width, (height / 8).max(1)),
        '▕' => {
            let count = (width / 8).max(1);
            Rect::new((width - count) as i32, 0, count, height)
        }
        '\u{e0b0}' | '\u{e0b2}' => {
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
                    canvas.hbar(left as i32, row as i32, count, 1, color);
                }
            }
            return true;
        }
        _ => return false,
    };
    canvas.fill_rect(rect, color);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn supplementary_masks_fit_and_never_replace_primary_text() {
        for size in [12, 14, 16, 18] {
            let mut font = PilotFont::load(size, true).unwrap();
            let width = font.columns_px;
            let mut pixels = alloc::vec![0; (width*font.rows_px) as usize];
            for glyph in '\u{e000}'..='\u{f8ff}' {
                let Some(id) = font.cache.faces()[2].glyph_id(glyph) else {
                    continue;
                };
                for primary in &font.cache.faces()[..2] {
                    assert!(primary.glyph_id(glyph).is_none());
                }
                let mask = font.cache.mask(2, id, width as u8).unwrap();
                assert!(mask.0.width <= width as usize && mask.0.height <= width as usize);
                pixels.fill(0);
                let mut canvas = Canvas::new(&mut pixels, width, width, font.rows_px);
                assert!(font.paint(&mut canvas, glyph, None, true, Color(0xffffffff)));
                assert!(pixels.iter().any(|&pixel| pixel != 0));
            }
            assert_eq!(font.stats().misses, 55);
        }
    }

    #[test]
    fn opaque_mask_blending_matches_canvas() {
        let fg = Color::rgb(17, 123, 91);
        let bg = Color::rgb(235, 241, 127);
        for coverage in 0..=255 {
            let mut pixels = [bg.0];
            blend_opaque_pixel(&mut Canvas::new(&mut pixels, 1, 1, 1), 0, 0, fg, coverage);
            assert_eq!(
                pixels[0],
                Color::rgba(fg.r(), fg.g(), fg.b(), coverage)
                    .blend_over(bg)
                    .0
            );
        }
    }

    #[test]
    fn masks_blend_and_reuse_on_both_backgrounds() {
        for size in [12, 14, 16, 18] {
            let mut font = PilotFont::new(size).unwrap();
            let (width, height) = (font.columns_px, font.rows_px);
            let mut pixels = alloc::vec![0; (width * height) as usize];
            for (foreground, background) in [(0xffffffff, 0xff000000), (0xff000000, 0xffffffff)] {
                pixels.fill(background);
                let mut canvas = Canvas::new(&mut pixels, width, width, height);
                assert!(font.paint(&mut canvas, 'M', None, false, Color(foreground)));
                assert!(pixels
                    .iter()
                    .any(|&pixel| pixel != foreground && pixel != background));
                assert!(pixels.iter().all(|&pixel| pixel >> 24 == 255));
            }
            assert_eq!(font.stats().hits, 1);
            assert_eq!(font.stats().misses, 1);
            let regular = pixels.clone();
            pixels.fill(0xffffffff);
            let mut canvas = Canvas::new(&mut pixels, width, width, height);
            assert!(font.paint(&mut canvas, 'M', None, true, Color(0xff000000)));
            assert_ne!(pixels, regular);
        }
    }

    #[test]
    fn all_fractional_blocks_fill_monotonically() {
        for size in [12, 14, 16, 18] {
            let font = PilotFont::new(size).unwrap();
            let (width, height) = (font.columns_px, font.rows_px);
            let mut pixels = alloc::vec![0; (width * height) as usize];
            let mut last = 0;
            for glyph in ('▉'..='▏').rev() {
                pixels.fill(0);
                let mut canvas = Canvas::new(&mut pixels, width, width, height);
                assert!(paint_geometry(&mut canvas, glyph, Color(0xffffffff)));
                let covered = pixels.iter().filter(|&&sample| sample != 0).count();
                assert!(covered > last);
                last = covered;
            }
        }
    }
}
