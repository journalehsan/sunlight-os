//! Keep the compact Fira atlas on ordinary lines. Shape Persian runs with
//! the same bounded Sun Font cache and licensed fallback used in Files.
use super::*;
use alloc::rc::Rc;
use core::cell::{OnceCell, RefCell};
use sun_font::advanced::{FontCache, SizedFont};
use sunlight_ui::font::EditingLine;

#[derive(Default)]
pub(super) struct EditorFont(OnceCell<RefCell<FontCache<'static>>>);

impl EditorFont {
    pub fn shaped(&self, text: &str) -> Option<SizedFont<'_, 'static>> {
        let arabic_script = |ch| matches!(ch, '\u{0600}'..='\u{06ff}' | '\u{0750}'..='\u{077f}' | '\u{08a0}'..='\u{08ff}');
        if text.len() > 4096 || !text.chars().any(arabic_script) {
            return None;
        }
        Some(self.localized())
    }
    pub fn localized(&self) -> SizedFont<'_, 'static> {
        let cache = self.0.get_or_init(|| {
            RefCell::new(
                FontCache::new(&[
                    include_bytes!("../../docs/fonts/Inter/static/Inter_18pt-Regular.ttf"),
                    include_bytes!("../../sunlight-clipman/fonts/NotoNaskhArabic-Regular.ttf"),
                ])
                .expect("bundled edit fonts"),
            )
        });
        SizedFont::new(cache, 15, 0).expect("editor fallback size")
    }
}

// The Fira atlas has a fixed advance for printable ASCII. Clip in cells
// before rasterizing, including when a decoration exposes just one token.
// Leave a cell on each side for overhang. Preserve shaped runs as a unit.
fn fixed_cells(text: &str) -> bool {
    text.bytes().all(|b| (32..=126).contains(&b))
}

impl VecText for EditorFont {
    fn editing_line(&self, text: &str) -> Option<Rc<dyn EditingLine>> {
        self.shaped(text)?.editing_line(text)
    }
    fn line_height(&self) -> u32 {
        F_MONO.line_height() + 4
    }
    fn measure_w(&self, text: &str) -> u32 {
        if fixed_cells(text) {
            (text.len() as u32).saturating_mul(F_MONO.measure_w("x"))
        } else if let Some(font) = self.shaped(text) {
            font.measure_w(text)
        } else {
            F_MONO.measure_w(text)
        }
    }
    fn draw(&self, c: &mut Canvas, text: &str, x: i32, y: i32, color: Color) -> i32 {
        self.draw_vcenter(c, text, x, y, self.line_height(), color)
    }
    fn draw_vcenter(
        &self,
        c: &mut Canvas,
        text: &str,
        x: i32,
        y: i32,
        h: u32,
        color: Color,
    ) -> i32 {
        if fixed_cells(text) {
            let advance = F_MONO.measure_w("x") as usize;
            let skip = (x.saturating_neg().max(0) as usize / advance)
                .saturating_sub(1)
                .min(text.len());
            let end = (skip + c.width as usize / advance + 4).min(text.len());
            F_MONO.draw_vcenter(
                c,
                &text[skip..end],
                x + (skip * advance) as i32,
                y,
                h,
                color,
            );
            x.saturating_add((text.len() * advance) as i32)
        } else if let Some(font) = self.shaped(text) {
            font.draw_vcenter(c, text, x, y, h, color)
        } else {
            F_MONO.draw_vcenter(c, text, x, y, h, color)
        }
    }
}

#[test]
fn persian_caret_and_selection_use_shaped_positions() {
    let font = EditorFont::default();
    let text = "سلام";
    let line = font.editing_line(text).unwrap();
    let x = |byte| {
        (0..line.stops())
            .map(|i| line.stop(i))
            .find(|stop| stop.0 == byte)
            .unwrap()
            .1
    };
    assert!(x(0) > x(text.len()));
    assert_eq!(line.stop(line.hit(x(0))).0, 0);
    let mut width = 0;
    line.highlight(0..text.len(), &mut |_, w| width += w);
    assert!(width > 0);
    assert!(font.editing_line("main.rs").is_none());
}

#[test]
fn mixed_direction_layout_maps_scalar_ranges_to_utf8_stops() {
    use sunlight_ui::widgets::{EditorDocument, TextPosition};
    let text = "abc سلام 123";
    let font = EditorFont::default();
    let line = font.editing_line(text).unwrap();
    let d = EditorDocument::new(text);
    for i in 0..line.stops() {
        let byte = line.stop(i).0;
        let pos = d.buffer().position_at_byte(0, byte).unwrap();
        assert_eq!(d.buffer().byte_in_line(pos), Some(byte));
    }
    let byte = |col| {
        d.buffer()
            .byte_in_line(TextPosition { line: 0, col })
            .unwrap()
    };
    let mut width = 0;
    line.highlight(byte(4)..byte(8), &mut |_, w| width += w);
    assert!(width > 0);
}

#[test]
fn ascii_atlas_has_uniform_advances() {
    for byte in 32u8..=126 {
        assert_eq!(
            F_MONO.measure_w(core::str::from_utf8(&[byte]).unwrap()),
            F_MONO.measure_w("x"),
            "{byte}"
        );
    }
}
