//! Keep the standard UI metrics, shaping Arabic-script lines with the same
//! Sunlight font catalog as Clipman. Only the Wayland thread paints.
use core::cell::RefCell;
use sun_font::{
    advanced::{FontCache, SizedFont},
    Typography,
};
use sunlight_ui::{Canvas, Color, VecText};

std::thread_local! {
    static CACHE: RefCell<FontCache<'static>> = RefCell::new(FontCache::new(&[
        include_bytes!("../../docs/fonts/Inter/static/Inter_18pt-Regular.ttf"),
        include_bytes!("../../sunlight-clipman/fonts/NotoNaskhArabic-Regular.ttf"),
    ]).expect("bundled conversation fonts"));
}

pub struct BodyFont;

fn with_font<T>(text: &str, render: impl FnOnce(&dyn VecText) -> T) -> T {
    if text.chars().any(|c| matches!(c, '\u{0600}'..='\u{08ff}')) {
        CACHE.with(|cache| render(&SizedFont::new(cache, 15, 0).unwrap()))
    } else {
        render(&Typography::UI_MEDIUM)
    }
}

impl VecText for BodyFont {
    fn line_height(&self) -> u32 {
        Typography::UI_MEDIUM.line_height()
    }
    fn measure_w(&self, text: &str) -> u32 {
        with_font(text, |f| f.measure_w(text))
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
        with_font(text, |f| f.draw_vcenter(c, text, x, y, h, color))
    }
}
