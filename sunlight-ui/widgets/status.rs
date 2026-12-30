//! StatusBar — fixed-height bottom bar with left/center/right sections.

use crate::geom::Rect;
use crate::paint::Canvas;
use crate::theme::Theme;

pub struct StatusBar<'a> {
    pub rect: Rect,
    pub left: &'a str,
    pub center: &'a str,
    pub right: &'a str,
}

impl<'a> StatusBar<'a> {
    pub const HEIGHT: u32 = 18;

    pub fn new(rect: Rect, left: &'a str, center: &'a str, right: &'a str) -> Self {
        Self {
            rect,
            left,
            center,
            right,
        }
    }

    pub fn draw(&self, canvas: &mut Canvas, theme: &Theme) {
        self.draw_with_font(canvas, theme, None);
    }

    pub fn draw_with_font(
        &self,
        canvas: &mut Canvas,
        theme: &Theme,
        font: Option<&dyn crate::VecText>,
    ) {
        canvas.fill_rect(self.rect, theme.panel_alt);
        // Top separator
        canvas.hbar(self.rect.x, self.rect.y, self.rect.w, 1, theme.border);

        if let Some(font) = font {
            let r = self.rect;
            let mid = r.x + (r.w as i32 - font.measure_w(self.center) as i32) / 2;
            let end = r.right() - 8 - font.measure_w(self.right) as i32;
            for (text, x, color) in [
                (self.left, r.x + 8, theme.text_dim),
                (self.center, mid, theme.text),
                (self.right, end, theme.text_dim),
            ] {
                font.draw_vcenter(canvas, text, x, r.y, r.h, color);
            }
            return;
        }
        let ty = self.rect.y + (Self::HEIGHT as i32 - 10) / 2;

        // Left
        canvas.draw_text(self.rect.x + 8, ty, self.left, theme.text_dim);

        // Center
        let cw = Canvas::measure_text(self.center);
        let cx = self.rect.x + (self.rect.w as i32 - cw as i32) / 2;
        canvas.draw_text(cx, ty, self.center, theme.text);

        // Right
        canvas.draw_text_right(self.rect, self.right, theme.text_dim, 8);
    }
}
