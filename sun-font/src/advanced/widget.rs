use super::alloc::{boxed::Box, rc::Rc, sync::Arc, vec::Vec};
use super::FontCache;
use super::{resolved_line, Line};
use core::cell::RefCell;
use sunlight_ui::font::PreparedRow;
use sunlight_ui::{font::VecText, theme::Color, Canvas};
use unicode_bidi::{BidiInfo, Level};
use unicode_segmentation::UnicodeSegmentation;

pub struct SizedFont<'ctx, 'bytes> {
    context: &'ctx RefCell<FontCache<'bytes>>,
    size: u8,
    first: usize,
    ascent: i32,
    height: u32,
}

impl<'ctx, 'bytes> SizedFont<'ctx, 'bytes> {
    pub fn new(context: &'ctx RefCell<FontCache<'bytes>>, size: u8, first: usize) -> Option<Self> {
        if !(1..=96).contains(&size) {
            return None;
        }
        let catalog = context.borrow();
        let faces = catalog.faces().get(first..)?;
        if faces.is_empty() {
            return None;
        }
        let (mut ascent, mut descent, mut gap) = (0, 0, 0);
        for face in faces {
            let units = face.shape.units_per_em();
            let scale = |value: i32| (value.max(0) * i32::from(size) + units - 1) / units;
            ascent = ascent.max(scale(face.shape.ascender() as i32));
            descent = descent.max(scale(-i32::from(face.shape.descender())));
            gap = gap.max(scale(face.shape.line_gap() as i32));
        }
        Some(Self {
            context,
            size,
            first,
            ascent,
            height: (ascent + descent + gap).max(1) as u32,
        })
    }
}

impl VecText for SizedFont<'_, '_> {
    fn editing_line(&self, text: &str) -> Option<Rc<dyn sunlight_ui::font::EditingLine>> {
        Some(Rc::new(Snapshot(
            self.context
                .borrow_mut()
                .line(text, self.size, self.first)?,
        )))
    }
    fn paragraph_rows(
        &self,
        text: &str,
        width: u32,
        rtl: Option<bool>,
    ) -> Option<Vec<Box<dyn PreparedRow + '_>>> {
        if text.len() > 4096 {
            return None;
        }
        let mut rows: Vec<Box<dyn PreparedRow>> = Vec::new();
        if rtl.is_none() {
            if let Some(line) = self.context.borrow_mut().line(text, self.size, self.first) {
                if libm_ceil(line.width) <= width {
                    rows.push(Box::new(Row(self, line)));
                    return Some(rows);
                }
            }
        }
        let bidi = BidiInfo::new(
            text,
            rtl.map(|rtl| if rtl { Level::rtl() } else { Level::ltr() }),
        );
        let catalog = self.context.borrow();
        let shape = |range| {
            let mut row = resolved_line(&bidi, range, &catalog.faces()[self.first..], self.size)?;
            for glyph in &mut row.glyphs {
                glyph.face += self.first;
            }
            Some(row)
        };
        for para in &bidi.paragraphs {
            let mut start = para.range.start;
            while start < para.range.end {
                let mut last = None;
                let mut preferred = None;
                for (offset, grapheme) in text[start..para.range.end].grapheme_indices(true) {
                    let end = start + offset + grapheme.len();
                    let line = shape(start..end)?;
                    if libm_ceil(line.width) > width && last.is_some() {
                        break;
                    }
                    last = Some((end, Arc::new(line)));
                    if grapheme
                        .chars()
                        .any(|ch| ch.is_whitespace() || matches!(ch, '_' | '-' | '.'))
                    {
                        preferred = last.clone();
                    }
                }
                let (end, line) = last?;
                let (end, line) = if end < para.range.end {
                    preferred.unwrap_or((end, line))
                } else {
                    (end, line)
                };
                rows.push(Box::new(Row(self, line)));
                start = end;
            }
        }
        Some(rows)
    }
    fn line_height(&self) -> u32 {
        self.height
    }
    fn measure_w(&self, text: &str) -> u32 {
        self.context
            .borrow_mut()
            .line(text, self.size, self.first)
            .map_or(u32::MAX, |line| libm_ceil(line.width))
    }
    fn draw(&self, canvas: &mut Canvas, text: &str, x: i32, y: i32, color: Color) -> i32 {
        let mut cache = self.context.borrow_mut();
        let Some(line) = cache.line(text, self.size, self.first) else {
            return x;
        };
        drop(cache);
        self.paint(canvas, &line, x, y, color);
        x + libm_ceil(line.width) as i32
    }
    fn draw_vcenter(
        &self,
        canvas: &mut Canvas,
        text: &str,
        x: i32,
        y: i32,
        height: u32,
        color: Color,
    ) -> i32 {
        self.draw(
            canvas,
            text,
            x,
            y + (height as i32 - self.height as i32) / 2,
            color,
        )
    }
}
struct Snapshot(Arc<Line>);
impl core::ops::Deref for Snapshot {
    type Target = Line;
    fn deref(&self) -> &Line {
        &self.0
    }
}
impl sunlight_ui::font::EditingLine for Snapshot {
    fn stops(&self) -> usize {
        self.carets.len()
    }
    fn stop(&self, index: usize) -> (usize, i32) {
        let caret = self.carets[index];
        (caret.byte, round(caret.x))
    }
    fn hit(&self, x: i32) -> usize {
        Line::hit(self, x as f32)
    }
    fn highlight(&self, range: core::ops::Range<usize>, emit: &mut dyn FnMut(i32, u32)) {
        for (left, right) in self.selection(range) {
            emit(round(left), (round(right) - round(left)).max(1) as u32);
        }
    }
}
struct Row<'font, 'ctx, 'bytes>(&'font SizedFont<'ctx, 'bytes>, Arc<Line>);
impl PreparedRow for Row<'_, '_, '_> {
    fn width(&self) -> u32 {
        libm_ceil(self.1.width)
    }
    fn paint(&self, canvas: &mut Canvas, x: i32, y: i32, color: Color) {
        self.0.paint(canvas, &self.1, x, y, color)
    }
}
impl SizedFont<'_, '_> {
    #[cfg(feature = "multilingual")]
    pub(crate) fn ink_bounds(&self, text: &str, x: i32, y: i32) -> Option<crate::Rect> {
        let line = self
            .context
            .borrow_mut()
            .line(text, self.size, self.first)?;
        let mut bounds: Option<crate::Rect> = None;
        self.for_each_mask(&line, x, y, |left, top, metrics, _| {
            if metrics.width > 0 && metrics.height > 0 {
                let ink = crate::Rect::new(left, top, metrics.width as u32, metrics.height as u32);
                bounds = Some(crate::extend_bounds(bounds, ink));
            }
        });
        bounds
    }
    fn for_each_mask(
        &self,
        line: &Line,
        x: i32,
        y: i32,
        mut visit: impl FnMut(i32, i32, &super::Metrics, &[u8]),
    ) {
        let mut cache = self.context.borrow_mut();
        for emoji in &line.emoji {
            if let Some(info) = crate::mtf2_glyph_info(crate::FONT_EMOJI, emoji.id) {
                let metrics = super::Metrics {
                    xmin: info.left as i32,
                    ymin: info.top as i32 - info.height as i32,
                    width: info.width as usize,
                    height: info.height as usize,
                };
                let mask = &crate::FONT_EMOJI
                    [info.pixel_offset..info.pixel_offset + metrics.width * metrics.height];
                visit(
                    x + round(emoji.x) + metrics.xmin,
                    y + self.ascent - info.top as i32,
                    &metrics,
                    mask,
                );
            }
        }
        for glyph in &line.glyphs {
            let Some(mask) = cache.mask(glyph.face, glyph.id, self.size) else {
                continue;
            };
            let (metrics, coverage) = &*mask;
            let left = x + (glyph.x + 0.5) as i32 + metrics.xmin;
            let top =
                y + self.ascent - round(glyph.y_offset_up) - metrics.ymin - metrics.height as i32;
            visit(left, top, metrics, coverage);
        }
    }
    fn paint(&self, canvas: &mut Canvas, line: &Line, x: i32, y: i32, color: Color) {
        self.for_each_mask(line, x, y, |left, top, metrics, coverage| {
            for (index, alpha) in coverage.iter().enumerate() {
                if *alpha != 0 {
                    canvas.blend_pixel(
                        left + (index % metrics.width) as i32,
                        top + (index / metrics.width) as i32,
                        Color::rgba(
                            color.r(),
                            color.g(),
                            color.b(),
                            (u16::from(*alpha) * u16::from(color.a()) / 255) as u8,
                        ),
                    );
                }
            }
        });
    }
}
fn round(value: f32) -> i32 {
    (value + if value < 0.0 { -0.5 } else { 0.5 }) as i32
}
fn libm_ceil(value: f32) -> u32 {
    let whole = value as u32;
    whole + u32::from(value > whole as f32)
}

/// Shared native input-field font selection, using the same faces and
/// shaping engine as Text Editor. Each consumer owns its bounded cache.
#[derive(Default)]
pub struct InputFonts(core::cell::OnceCell<RefCell<FontCache<'static>>>);

impl InputFonts {
    pub fn sized(&self, pixels: u8) -> SizedFont<'_, 'static> {
        let cache = self
            .0
            .get_or_init(|| RefCell::new(FontCache::desktop().expect("bundled input fonts")));
        SizedFont::new(cache, pixels.clamp(1, 96), 0).expect("bounded input font size")
    }
}
