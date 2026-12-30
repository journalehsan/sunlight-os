use crate::{
    fontatlas::{alpha_blend, draw_text, line_height, measure_text, FontSize::*},
    framebuffer::Framebuffer,
    interaction::Rect,
    layout::{palette::*, FOOTER_HEIGHT, HEADER_HEIGHT},
};

#[derive(Clone, Copy)]
pub struct Icon(usize, u32);
include!(concat!(env!("OUT_DIR"), "/console.rs"));

impl Icon {
    #[cfg(feature = "shaped-grid")]
    pub(crate) fn draw_cell(self, fb: &mut Framebuffer, x: u32, y: u32, size: u32, ink: u32) {
        let masks = include_bytes!(concat!(env!("OUT_DIR"), "/console.mask"));
        for row in 0..size {
            for col in 0..size {
                let src = (row * self.1 / size) * self.1 + col * self.1 / size;
                let alpha = masks[self.0 + src as usize];
                let bg = fb.get_pixel(x + col, y + row);
                fb.put_pixel(x + col, y + row, alpha_blend(bg, ink, alpha));
            }
        }
    }

    pub fn draw(self, fb: &mut Framebuffer, left: u32, center: u32, ink: u32) {
        let masks = include_bytes!(concat!(env!("OUT_DIR"), "/console.mask"));
        let top = center.saturating_sub(self.1 / 2);
        for row in 0..self.1 {
            for col in 0..self.1 {
                let alpha = masks[self.0 + (row * self.1 + col) as usize];
                if alpha != 0 {
                    let background = fb.get_pixel(left + col, top + row);
                    fb.put_pixel(left + col, top + row, alpha_blend(background, ink, alpha));
                }
            }
        }
    }
}

pub fn inset(row: u32, height: u32, radius: u32) -> u32 {
    let distance = radius.saturating_sub(row.min(height - 1 - row) + 1);
    radius - (radius * radius - distance * distance).isqrt()
}

pub fn rounded(fb: &mut Framebuffer, rect: Rect, radius: u32, color: u32, alpha: u8) {
    let radius = radius.min(rect.h / 2).min(rect.w / 2);
    for row in 0..rect.h {
        let skip = inset(row, rect.h, radius);
        let top = rect.y + row;
        if alpha == 255 {
            fb.hline(rect.x + skip, top, rect.w - 2 * skip, color);
        } else {
            for col in rect.x + skip..rect.x + rect.w - skip {
                fb.put_pixel(col, top, alpha_blend(fb.get_pixel(col, top), color, alpha));
            }
        }
    }
}

pub fn control(fb: &mut Framebuffer, rect: Rect, focus: bool, hover: bool, pressed: bool) {
    let edge = if focus {
        0xffa439
    } else if hover {
        0xbc9775
    } else {
        0x655852
    };
    if focus {
        for padding in (1..=5).rev() {
            rounded(
                fb,
                Rect::new(
                    rect.x.saturating_sub(padding),
                    rect.y.saturating_sub(padding),
                    rect.w + 2 * padding,
                    rect.h + 2 * padding,
                ),
                7 + padding,
                ACCENT,
                10,
            );
        }
    }
    rounded(fb, rect, 7, edge, 210);
    let fill = if pressed {
        0x704025
    } else if focus {
        0x492e1c
    } else if hover {
        0x433836
    } else {
        0x211e1e
    };
    rounded(
        fb,
        Rect::new(
            rect.x + 1,
            rect.y + 1,
            rect.w.saturating_sub(2),
            rect.h.saturating_sub(2),
        ),
        6,
        fill,
        236,
    );
}

pub fn header(fb: &mut Framebuffer, status: &str, user: Option<&str>) {
    let mid = HEADER_HEIGHT / 2;
    SUN_22.draw(fb, 16, mid, ACCENT);
    draw_text(
        fb,
        "SunlightOS",
        46,
        mid - line_height(MonoBold) / 2,
        TEXT,
        MonoBold,
    );
    let mut right = fb.width().saturating_sub(16);
    let mode = if user.is_some() { "TTY 1" } else { "TTY Mode" };
    let width = measure_text(mode, MonoRegular) + 40;
    right = right.saturating_sub(width);
    rounded(fb, Rect::new(right, mid - 13, width, 26), 6, 0x594333, 255);
    rounded(
        fb,
        Rect::new(right + 1, mid - 12, width - 2, 24),
        5,
        0x2b211a,
        255,
    );
    TERMINAL_16.draw(fb, right + 8, mid, ACCENT);
    let top = mid - line_height(MonoRegular) / 2;
    draw_text(fb, mode, right + 30, top, 0xffca8c, MonoRegular);
    let mut fields = status.split(" | ");
    let cpu = fields
        .next()
        .filter(|text| !text.is_empty())
        .unwrap_or("CPU --");
    let ram = fields.next().unwrap_or("RAM --");
    let clock = fields.next().unwrap_or("--:--:--");
    let clock = match clock.split_once(' ') {
        Some((time, abbreviation)) if abbreviation.len() < 2 => time,
        _ => clock,
    };
    let network = fields.next().unwrap_or("NET --");
    let account = user.unwrap_or("");
    for (icon, label, suffix) in [
        (ACCOUNT_16, account, "@sunlight"),
        (NETWORK_16, network, ""),
        (CLOCK_16, clock, ""),
        (MEMORY_16, ram, ""),
        (PROCESSOR_16, cpu, ""),
    ] {
        if label.is_empty() {
            continue;
        }
        let width = 22 + measure_text(label, MonoRegular) + measure_text(suffix, MonoRegular);
        if right < 156 + width {
            continue;
        }
        right -= width + 20;
        icon.draw(fb, right, mid, 0xe1a96f);
        let end = draw_text(fb, label, right + 22, top, 0xd9cdc2, MonoRegular);
        draw_text(fb, suffix, end, top, 0xd9cdc2, MonoRegular);
        fb.vline(right + width + 10, mid - 7, 14, SEPARATOR);
    }
}

pub fn shortcuts(fb: &mut Framebuffer, hints: &[(&str, &str)], after: Option<u32>) {
    let center = fb.height().saturating_sub(FOOTER_HEIGHT / 2);
    let key_width = |key: &str| match key {
        "Up" => 26,
        "Space/UpDown" => measure_text("Space/", Caption) + 40,
        _ => measure_text(key, Caption) + 12,
    };
    let width = |count: usize| {
        hints[..count]
            .iter()
            .map(|(key, label)| key_width(key) + measure_text(label, Caption) + 22)
            .sum::<u32>()
            .saturating_sub(16)
    };
    let mut count = hints.len();
    let available = fb.width().saturating_sub(after.unwrap_or(0) + 24);
    while count > 0 && width(count) > available {
        count -= 1;
    }
    let mut left = if after.is_some() {
        fb.width().saturating_sub(width(count) + 16)
    } else {
        fb.width().saturating_sub(width(count)) / 2
    };
    let top = center.saturating_sub(line_height(Caption) / 2);
    for &(key, label) in &hints[..count] {
        let size = key_width(key);
        rounded(
            fb,
            Rect::new(left, center.saturating_sub(10), size, 20),
            4,
            0x424043,
            255,
        );
        rounded(
            fb,
            Rect::new(left + 1, center.saturating_sub(9), size - 2, 18),
            3,
            0x242426,
            255,
        );
        match key {
            "Up" => UP_14.draw(fb, left + 6, center, TEXT),
            "Space/UpDown" => {
                let end = draw_text(fb, "Space/", left + 6, top, TEXT, Caption);
                UP_14.draw(fb, end, center, TEXT);
                DOWN_14.draw(fb, end + 14, center, TEXT);
            }
            _ => {
                draw_text(fb, key, left + 6, top, TEXT, Caption);
            }
        }
        left = draw_text(fb, label, left + size + 6, top, TEXT_DIM, Caption) + 16;
    }
}
