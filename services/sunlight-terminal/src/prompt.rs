use super::{Canvas, FontRole, Rect, TerminalViewport, TERM_SURFACE};
use sunlight_tui::{
    icons::{Icon, MaterialV1, SymbolProfile},
    theme::Role,
    width::{cells, prefix},
};
use sunlight_ui::Color;

fn rgb(role: Role) -> u32 {
    let (red, green, blue) = role.colors().0;
    u32::from_be_bytes([255, red, green, blue])
}

fn colors(theme: &str, key: u8) -> (u32, u32) {
    use Role::*;
    let accent = match key {
        b'k' => Success,
        b'e' | b'r' => Error,
        b't' | b'b' => Muted,
        b'g' => Media,
        _ if theme == "m" => Info,
        _ => Accent,
    };
    if theme == "p" {
        return (rgb(Primary), TERM_SURFACE);
    }
    match (theme, key) {
        ("s", b'a') => (rgb(Canvas), rgb(Source)),
        ("s", b'u') => (rgb(Canvas), rgb(Accent)),
        ("s", b'd') => (rgb(Canvas), 0xffff903e),
        ("m", b'a') => (rgb(Primary), 0xff253c72),
        ("m", b'u') => (rgb(Canvas), rgb(Info)),
        ("m", b'd') => (rgb(Canvas), rgb(Media)),
        _ => (rgb(accent), TERM_SURFACE),
    }
}

impl TerminalViewport {
    pub(super) fn draw_prompt(
        &mut self,
        canvas: &mut Canvas,
        frame: &str,
        cell: u32,
    ) -> (u32, u32) {
        let mut fields = frame.split('\t');
        let theme = fields.next().unwrap_or("");
        let columns = canvas.width / cell.max(1);
        let mut left = 0;
        let mut right = columns;
        let height = canvas.height;
        let max_left = columns.saturating_sub(12).min(columns * 2 / 3);
        let mut previous = TERM_SURFACE;
        for field in fields.take(10) {
            let Some(text) = field.get(1..) else { continue };
            let key = field.as_bytes()[0];
            let side = matches!(key, b'b' | b't');
            if (key == b'u' && columns < 57) || (matches!(key, b'a' | b'g') && columns < 38) {
                continue;
            }
            let (foreground, background) = colors(theme, key);
            let arrow = previous != TERM_SURFACE && !side;
            let padding = u32::from(background != TERM_SURFACE);
            let extra = padding * 2 + u32::from(arrow) + u32::from(padding == 0);
            let available = if side {
                right.saturating_sub(max_left + 12)
            } else {
                max_left.saturating_sub(left)
            };
            let reserve = match key {
                b'd' => 7,
                b'a' | b'u' | b'g' => 12,
                _ => 0,
            };
            let limit = available.saturating_sub(extra + reserve) as usize;
            let text = if cells(text) > limit {
                if key != b'd' {
                    continue;
                }
                prefix(
                    text.rsplit('/')
                        .find(|part| !part.is_empty())
                        .unwrap_or(text),
                    limit,
                )
            } else {
                text
            };
            if text.is_empty() {
                continue;
            }
            let width = cells(text) as u32 + extra;
            let mut column = if side {
                right -= width;
                right
            } else {
                let start = left;
                left += width;
                start
            };
            canvas.fill_rect(
                Rect::new((column * cell) as i32, 0, width * cell, height),
                Color(background),
            );
            if arrow {
                let radius = height.div_ceil(2).max(1);
                for row in 0..height {
                    let span = (row.min(height - 1 - row) + 1) * cell / radius;
                    canvas.fill_rect(
                        Rect::new((column * cell) as i32, row as i32, span, 1),
                        Color(previous),
                    );
                }
                column += 1;
            }
            if !side {
                previous = background
            }
            column += padding;
            for character in text.chars() {
                let mut bytes = [0; 4];
                let scalar = character.encode_utf8(&mut bytes);
                let span = cells(scalar) as u32;
                if span == 0 || column >= columns {
                    continue;
                }
                let mut target =
                    canvas.sub_canvas(Rect::new((column * cell) as i32, 0, span * cell, height));
                #[cfg(feature = "font-pilot")]
                let painted = self.font.as_mut().is_some_and(|font| {
                    let glyph = if key == b'a' && font.symbols() {
                        MaterialV1
                            .symbol(Icon::Sunlight)
                            .map_or(character, |mark| mark.glyph)
                    } else {
                        character
                    };
                    font.paint(&mut target, glyph, None, false, Color(foreground))
                });
                #[cfg(not(feature = "font-pilot"))]
                let painted = false;
                if !painted {
                    sun_font::draw_text(
                        &mut target,
                        scalar,
                        0,
                        0,
                        &sun_font::TextStyle::new(FontRole::MonoRegular, Color(foreground)),
                    );
                }
                column += span;
            }
        }
        (left * cell, (columns - right) * cell)
    }
}
