use super::*;
use alloc::vec::Vec;
use chronos_core::{Rgb8, DEFAULT_VGA_PALETTE, VGA_FONT_16, VGA_FRAMEBUFFER_BYTES, VGA_HEIGHT};
use sunlight_ui::{Canvas, Color};

#[derive(Default)]
pub(super) struct Cache {
    frame: Option<(Rect, Rect, Rect, u64)>,
    text: Vec<u64>,
    graphics: Vec<Rgb8>,
    palette: Option<u64>,
    phase: bool,
    blinking: bool,
}
fn rgb(p: Rgb8) -> Color {
    Color::rgb(p.r, p.g, p.b)
}
fn edge(n: u32, size: u32, source: u32) -> i32 {
    (n * size).div_ceil(source) as i32
}
const DOS_MOUSE_CURSOR_OUTLINE: [u16; 16] = [
    0x8000, 0xc000, 0xe000, 0xf000, 0xf800, 0xfc00, 0xfe00, 0xff00, 0xff80, 0xfc00, 0xdc00, 0x8e00,
    0x0600, 0x0700, 0x0300, 0x0000,
];
const DOS_MOUSE_CURSOR_FILL: [u16; 16] = [
    0x0000, 0x4000, 0x6000, 0x7000, 0x7800, 0x7c00, 0x7e00, 0x7f00, 0x7c00, 0x5800, 0x0c00, 0x0400,
    0x0200, 0x0200, 0x0000, 0x0000,
];
impl ChronosView {
    /// Coalesce running frames, always flush a stopped guest's final frame.
    pub fn needs_paint(&self, now: u64) -> bool {
        if self.inner().is_none() {
            return false;
        }
        let Some(s) = self.session() else {
            return false;
        };
        self.cache.frame.is_none_or(|(_, v, _, generation)| {
            Some(v) != self.viewport() || generation != s.display().video_mode_generation()
        }) || (self.cache.blinking && self.cache.phase != (now / 500 % 2 == 0))
            || (s.pending
                && (now.saturating_sub(s.presented) >= 16
                    || !matches!(s.status(), GuestState::Running)))
    }
    /// Use retained only when this same surface still contains the previous
    /// frame. Fresh Wayland SHM or rotated native buffers require false.
    pub fn paint(&mut self, c: &mut Canvas, now: u64, retained: bool) {
        if self.hidden {
            return;
        }
        let screen = Rect::new(0, 0, c.width, c.height);
        let Some(area) = self.bounds.intersect(screen) else {
            return;
        };
        let black = Color::rgb(0, 0, 0);
        let Some(v) = self.viewport() else {
            c.fill_rect(area, black);
            self.cache.frame = None;
            return;
        };
        let Some(clip) = self
            .inner()
            .and_then(|b| b.intersect(v))
            .and_then(|b| b.intersect(screen))
        else {
            self.cache.frame = None;
            c.fill_rect(area, black);
            return;
        };
        let s = self.session.as_mut().unwrap();
        let r = &mut s.runtime;
        let cache = &mut self.cache;
        let frame = (area, v, clip, r.video_mode_generation());
        let reset = cache.frame != Some(frame);
        if reset || !retained {
            c.fill_rect(area, black)
        }
        cache.phase = now / 500 % 2 == 0;
        cache.blinking = false;
        match r.video_mode() {
            GuestVideoMode::Text80x25Color => {
                cache.text.resize(2000, 0);
                let cursor = r.text_cursor_visible()
                    && matches!(
                        r.state(),
                        GuestState::Ready
                            | GuestState::WaitingForInput
                            | GuestState::Running
                            | GuestState::YieldedUntilTimer
                    );
                cache.blinking = cursor;
                for i in 0..2000 {
                    let (col, row) = (i % 80, i / 80);
                    let cell = r.cell(col, row);
                    let attr = r.text_attribute(cell.attribute);
                    cache.blinking |= attr.blink;
                    let shape = if cursor
                        && cache.phase
                        && col == r.cursor_column()
                        && row == r.cursor_row()
                    {
                        r.cursor_shape()
                    } else {
                        0xffff
                    };
                    let fg = if attr.blink && !cache.phase {
                        attr.background
                    } else {
                        attr.foreground
                    };
                    let stamp = u32::from_le_bytes([cell.character, fg, attr.background, 0]) as u64
                        | (shape as u64) << 32;
                    if retained && !reset && cache.text[i] == stamp {
                        continue;
                    }
                    cache.text[i] = stamp;
                    let colors = [
                        rgb(DEFAULT_VGA_PALETTE[attr.background as usize]),
                        rgb(DEFAULT_VGA_PALETTE[fg as usize]),
                    ];
                    let x0 = clip.x.max(v.x + edge(col as u32, v.w, 80));
                    let x1 = clip.right().min(v.x + edge(col as u32 + 1, v.w, 80));
                    let y0 = clip.y.max(v.y + edge(row as u32, v.h, 25));
                    let y1 = clip.bottom().min(v.y + edge(row as u32 + 1, v.h, 25));
                    for y in y0..y1 {
                        let line = ((y - v.y) as u32 * 400 / v.h % 16) as u16;
                        let bits = VGA_FONT_16[cell.character as usize * 16 + line as usize];
                        let underline = (shape >> 8 & 31..=shape & 31).contains(&line);
                        for x in x0..x1 {
                            let dot = (x - v.x) as u32 * 720 / v.w % 9;
                            let ink = if dot == 8 {
                                (0xc0..=0xdf).contains(&cell.character) && bits & 1 != 0
                            } else {
                                bits & (128 >> dot) != 0
                            };
                            c.put_pixel(x, y, colors[(ink || underline) as usize]);
                        }
                    }
                }
            }
            GuestVideoMode::Vga320x200x256 => {
                cache
                    .graphics
                    .resize(VGA_FRAMEBUFFER_BYTES, Rgb8::default());
                let mut dirty = r.take_graphics_dirty_rows();
                if reset || cache.palette != Some(r.palette_generation()) {
                    dirty = [true; VGA_HEIGHT]
                }
                if !r.convert_graphics_rows(&dirty, &mut cache.graphics) {
                    cache.frame = None;
                    return;
                }
                cache.palette = Some(r.palette_generation());
                let pointer = self.focused && r.mouse().cursor_visible();
                let (mx, my) = r.mouse().framebuffer_position();
                for y in clip.y..clip.bottom() {
                    let sy = (y - v.y) as usize * 200 / v.h as usize;
                    for x in clip.x..clip.right() {
                        let sx = (x - v.x) as usize * 320 / v.w as usize;
                        let mut color = rgb(cache.graphics[sy * 320 + sx]);
                        let dx = sx.wrapping_sub(mx as usize);
                        let dy = sy.wrapping_sub(my as usize);
                        if pointer && dx < 16 && dy < 16 {
                            if DOS_MOUSE_CURSOR_FILL[dy] & (0x8000 >> dx) != 0 {
                                color = Color::rgb(255, 255, 255)
                            } else if DOS_MOUSE_CURSOR_OUTLINE[dy] & (0x8000 >> dx) != 0 {
                                color = black
                            }
                        }
                        c.put_pixel(x, y, color)
                    }
                }
            }
        }
        cache.frame = Some(frame);
        s.pending = false;
        s.presented = now;
    }
}
impl Cache {
    pub(super) fn invalidate(&mut self) {
        self.frame = None;
    }
}
