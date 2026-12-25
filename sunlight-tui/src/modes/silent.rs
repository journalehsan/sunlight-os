use crate::{
    chrome::{inset, rounded, SUN_112, SUN_160},
    fontatlas::{alpha_blend, draw_text, measure_text, FontSize::*},
    framebuffer::Framebuffer,
    interaction::Rect,
    layout::palette::*,
};

pub fn render_silent(fb: &mut Framebuffer, progress: u32, full: bool) {
    let center = fb.width() / 2;
    let height = fb.height();
    let compact = height < 570;
    let logo_y = height * 43 / 100;
    let width = 420.min(fb.width().saturating_sub(48));
    let left = center.saturating_sub(width / 2);
    let track = logo_y + if compact { 124 } else { 180 };
    if full {
        let radius = height.max(1) * 3 / 4;
        for row in 0..height {
            let vertical = row.abs_diff(logo_y).pow(2);
            for col in 0..fb.width() {
                let distance = vertical + center.abs_diff(col).pow(2);
                let glow =
                    255u32.saturating_sub(distance.saturating_mul(255) / (radius * radius).max(1));
                let alpha = glow.pow(3) / 65025;
                let base = alpha_blend(BG, 0x351e0e, alpha as u8);
                let inner = 100u32.saturating_sub(distance / 160);
                fb.put_pixel(col, row, alpha_blend(base, 0x7a350c, inner as u8));
            }
        }
        let (sun, half, title) = if compact {
            (SUN_112, 56, Title)
        } else {
            (SUN_160, 80, Wordmark)
        };
        sun.draw(fb, center.saturating_sub(half), logo_y, 0xff9128);
        let mut centered = |label, top, ink, size| {
            draw_text(
                fb,
                label,
                center.saturating_sub(measure_text(label, size) / 2),
                top,
                ink,
                size,
            );
        };
        centered("SunlightOS", logo_y + half, TEXT, title);
        centered(
            "Loading system components...",
            track + 23,
            0xc8b6a6,
            MonoRegular,
        );
        centered(
            "[Press ESC or Tab to view boot logs]",
            height.saturating_sub(48),
            TEXT_DIM,
            Caption,
        );
    }
    rounded(fb, Rect::new(left, track, width, 14), 7, 0x785339, 255);
    rounded(
        fb,
        Rect::new(left + 1, track + 1, width.saturating_sub(2), 12),
        6,
        0x24170f,
        255,
    );
    let fill = width.saturating_sub(6) * progress / 1000;
    for row in 0..8 {
        let edge = inset(row, 8, 4);
        for col in edge..fill.saturating_sub(edge) {
            let ink = alpha_blend(0xf57815, 0xffb640, (col * 255 / fill) as u8);
            fb.put_pixel(left + 3 + col, track + 3 + row, ink);
        }
    }
}
