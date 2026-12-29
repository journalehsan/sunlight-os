use super::*;
use sun_font::FontRole;
pub fn paint_cell(
    target: &mut Canvas,
    cell: sunlight_tty::grid::Cell,
    fg: u32,
    bg: u32,
    font: Option<&mut PilotFont>,
) {
    let (width, cell_h) = (target.width, target.height);
    target.fill_rect(Rect::new(0, 0, width, cell_h), sunlight_ui::Color(bg));
    if cell.ch != ' '
        && !sunlight_tty::grid::paint_terminal_symbol(cell.ch, width, cell_h, |x, y, w, h| {
            target.fill_rect(Rect::new(x as i32, y as i32, w, h), sunlight_ui::Color(fg));
        })
    {
        #[cfg(feature = "fira")]
        let has_font = font.is_some();
        #[cfg(feature = "fira")]
        let outlined = font.is_some_and(|font| {
            let color = sunlight_ui::Color(fg);
            font_pilot::paint_geometry(target, cell.ch, color)
                || font.paint(target, cell.ch, cell.mark, cell.bold, color)
        });
        #[cfg(not(feature = "fira"))]
        let outlined = {
            let _ = font;
            false
        };
        if !outlined {
            let mut bytes = [0; 4];
            let text = cell.ch.encode_utf8(&mut bytes);
            let role = if cell.bold {
                FontRole::MonoMedium
            } else {
                FontRole::MonoRegular
            };
            #[cfg(feature = "fira")]
            let origin = if has_font {
                (width as i32 - sun_font::measure_text(text, role).w as i32) / 2
            } else {
                0
            };
            #[cfg(not(feature = "fira"))]
            let origin = 0;
            sun_font::draw_text(
                target,
                text,
                origin,
                (cell_h.saturating_sub(sun_font::line_height(role)) / 2) as i32,
                &sun_font::TextStyle::new(role, sunlight_ui::Color(fg)),
            );
        }
    }
    if cell.underline {
        target.hbar(0, cell_h as i32 - 3, width, 1, sunlight_ui::Color(fg));
    }
}
