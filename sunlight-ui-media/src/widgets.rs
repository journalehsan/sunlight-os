use crate::{Command, Controller, Picture, Rejected, Snapshot, State};
use alloc::{format, string::String};
use sunlight_media::video::{BgraLayout, DecodedFrame};
use sunlight_ui::{
    widgets::{Button, ButtonState, Slider},
    Canvas, Color, Event, Point, Rect, Theme, UiSymbol,
};

#[derive(Default, Clone, Copy, PartialEq, Eq)]
pub enum Fit {
    #[default]
    Contain,
    Cover,
    Stretch,
}

#[derive(Default)]
pub struct MediaView {
    pub fit: Fit,
    pub hidden: bool,
}
impl MediaView {
    /// The host supplies the viewport clip in canvas coordinates and paints
    /// any letterbox background. No subscription, playback or window ownership.
    pub fn draw(
        &self,
        c: &mut Canvas,
        r: Rect,
        clip: Rect,
        s: &Snapshot,
        poster: Option<&Picture>,
    ) {
        if self.hidden {
            return;
        }
        let picture = if matches!(s.state, State::Ready | State::Loading | State::Idle) {
            poster.or(s.picture.as_deref())
        } else {
            s.picture.as_deref()
        };
        let Some(p) = picture else { return };
        self.paint(c, r, clip, p.layout, &p.pixels);
    }

    /// Direct presentation for hosts already owning a VideoSession. No
    /// allocation, snapshot copy or retention beyond the current paint.
    pub fn draw_frame(&self, c: &mut Canvas, r: Rect, clip: Rect, frame: &DecodedFrame) {
        if !self.hidden {
            self.paint(c, r, clip, frame.layout(), frame.pixels());
        }
    }

    fn paint(&self, c: &mut Canvas, r: Rect, clip: Rect, layout: BgraLayout, pixels: &[u8]) {
        let Some(visible) = r
            .intersect(clip)
            .and_then(|v| v.intersect(Rect::new(0, 0, c.width, c.height)))
        else {
            return;
        };
        let (w, h) = (r.w as i64, r.h as i64);
        let (pw, ph) = (layout.width() as i64, layout.height() as i64);
        let (dw, dh) = match self.fit {
            Fit::Stretch => (w, h),
            fit if (w * ph <= h * pw) == (fit == Fit::Contain) => (w, (w * ph / pw).max(1)),
            _ => ((h * pw / ph).max(1), h),
        };
        let left = r.x as i64 + (w - dw) / 2;
        let top = r.y as i64 + (h - dh) / 2;
        for y in visible.y..visible.bottom() {
            if (y as i64) < top || y as i64 >= top + dh {
                continue;
            }
            let row = ((y as i64 - top) * ph / dh) as usize * layout.stride();
            for x in visible.x..visible.right() {
                if (x as i64) < left || x as i64 >= left + dw {
                    continue;
                }
                let i = row + ((x as i64 - left) * pw / dw) as usize * 4;
                c.put_pixel(
                    x,
                    y,
                    Color(u32::from_le_bytes(pixels[i..i + 4].try_into().unwrap())),
                );
            }
        }
    }
}

#[derive(Default)]
pub struct MediaPlayer {
    pub view: MediaView,
    /// None disables requests. Some is the current host-confirmed state.
    pub fullscreen: Option<bool>,
    focus: usize,
}
#[derive(Debug, PartialEq, Eq)]
pub enum Response {
    Ignored,
    Changed,
    Fullscreen(bool),
}
fn time(ms: u64) -> String {
    format!("{}:{:02}", ms / 60000, ms / 1000 % 60)
}

const PLAY: usize = 0;
const STOP: usize = 1;
const SEEK: usize = 2;
const MUTE: usize = 3;
const VOLUME: usize = 4;
const FULL: usize = 5;

struct Controls {
    rect: [Rect; 6],
    enabled: [bool; 6],
}
impl MediaPlayer {
    fn controls(&self, r: Rect, s: &Snapshot) -> Controls {
        let y = r.bottom() - 36;
        let x = r.x + 8;
        let live = s.can_play();
        let audio = live && s.audio.is_some();
        Controls {
            rect: [
                Rect::new(x, y, 74, 28),
                Rect::new(x + 80, y, 52, 28),
                Rect::new(x, y - 30, r.w.saturating_sub(16), 24),
                Rect::new(x + 138, y, 60, 28),
                Rect::new(x + 204, y, r.w.saturating_sub(268), 28),
                Rect::new(r.right() - 50, y, 42, 28),
            ],
            enabled: [
                live,
                live,
                live && s.seekable() && s.duration_ms.is_some_and(|d| d > 0),
                audio,
                audio,
                self.fullscreen.is_some() && s.picture.is_some(),
            ],
        }
    }
    /// Minimum composite size 320 by 96. Use MediaView for smaller embeds.
    pub fn draw(&self, c: &mut Canvas, r: Rect, t: &Theme, s: &Snapshot) {
        if self.view.hidden || r.w < 320 || r.h < 96 {
            return;
        }
        let area = Rect::new(r.x, r.y, r.w, r.h - 96);
        c.fill_rect(r, t.panel);
        c.fill_rect(area, t.bg);
        self.view.draw(c, area, area, s, None);
        if s.audio.is_some() && area.h >= 24 {
            c.draw_ui_symbol_centered(area, UiSymbol::Music, t.text)
        }
        let Controls { rect, enabled } = self.controls(r, s);
        let duration = s.duration_ms.map(time).unwrap_or_else(|| "--:--".into());
        let status = match s.state {
            State::Idle => "No media",
            State::Loading => "Loading...",
            State::Error => s.error.unwrap_or("Playback failed"),
            State::Ready => "Ready",
            State::Playing => "Playing",
            State::Paused => "Paused",
            State::Ended => "Ended",
        };
        let line = Rect::new(r.x + 8, area.bottom(), r.w - 16, 28);
        let timing = format!("{} / {}", time(s.position_ms), duration);
        if s.state != State::Error {
            c.draw_text_right(line, &timing, t.text, 0)
        }
        if let Some(clipped) = line.intersect(Rect::new(0, 0, c.width, c.height)) {
            let mut sub = c.sub_canvas(clipped);
            sub.draw_text(0, 6, status, t.text);
        }
        let playing = s.state == State::Playing;
        let play = if playing {
            "Pause"
        } else if s.state == State::Ended {
            "Replay"
        } else {
            "Play"
        };
        for (i, label) in [
            (PLAY, play),
            (STOP, "Stop"),
            (MUTE, if s.muted { "Unmute" } else { "Mute" }),
            (
                FULL,
                if self.fullscreen == Some(true) {
                    "Exit"
                } else {
                    "Full"
                },
            ),
        ] {
            if i >= MUTE && !enabled[i] {
                continue;
            }
            let mut button = Button::secondary(rect[i], label);
            button.primary = i == PLAY;
            if !enabled[i] {
                button.state = ButtonState::Disabled
            }
            button.draw(c, t);
        }
        if enabled[PLAY] {
            c.draw_ui_symbol(
                rect[PLAY].x + 3,
                rect[PLAY].y + 9,
                if playing {
                    UiSymbol::Pause
                } else {
                    UiSymbol::Play
                },
                t.bg,
            );
        }
        if enabled[VOLUME] {
            Slider::new(rect[VOLUME])
                .with_value(s.volume.into())
                .draw(c, t)
        } else if s.picture.is_some() {
            c.draw_text(rect[MUTE].x, rect[MUTE].y + 6, "Video only", t.text_dim);
        }
        let seek = rect[SEEK];
        let progress = s.position_ms.saturating_mul(1000) / s.duration_ms.unwrap_or(1).max(1);
        if enabled[SEEK] {
            Slider::new(seek)
                .with_range(0, 1000)
                .with_value(progress.min(1000) as u32)
                .draw(c, t)
        } else if s.duration_ms.is_some() {
            c.hbar(seek.x, seek.y + 10, seek.w, 4, t.border);
            c.hbar(
                seek.x,
                seek.y + 10,
                (seek.w as u64 * progress.min(1000) / 1000) as u32,
                4,
                t.accent,
            );
        }
        if enabled[self.focus] {
            c.draw_rect(rect[self.focus].inset(-2), t.accent)
        }
    }
    /// Route keyboard input only while this composite has focus.
    pub fn update(
        &mut self,
        e: Event,
        r: Rect,
        controller: &mut Controller,
    ) -> Result<Response, Rejected> {
        use Response::*;
        if self.view.hidden || r.w < 320 || r.h < 96 {
            return Ok(Ignored);
        }
        let s = controller.snapshot();
        let Controls { rect, enabled } = self.controls(r, s);
        let action = match e {
            Event::Click { x, y } => {
                let Some(i) = (0..6).find(|&i| enabled[i] && rect[i].contains(Point::new(x, y)))
                else {
                    return Ok(Ignored);
                };
                self.focus = i;
                i
            }
            Event::KeyPress {
                keycode: 0x0f,
                pressed: true,
                ctrl: false,
                alt: false,
                super_key: false,
                shift,
                ..
            } => {
                for _ in 0..6 {
                    self.focus = (self.focus + if shift { 5 } else { 1 }) % 6;
                    if enabled[self.focus] {
                        return Ok(Changed);
                    }
                }
                return Ok(Ignored);
            }
            Event::Key(' ') => PLAY,
            Event::Key('\n' | '\r') => self.focus,
            Event::Key('m' | 'M') => MUTE,
            Event::Key('f' | 'F') => FULL,
            Event::Key('\u{1b}')
            | Event::KeyPress {
                keycode: 1,
                pressed: true,
                ..
            } if self.fullscreen == Some(true) => return Ok(Fullscreen(false)),
            Event::KeyPress {
                keycode: 0x4b | 0x4d,
                pressed: true,
                ctrl: false,
                alt: false,
                super_key: false,
                ..
            } if matches!(self.focus, SEEK | VOLUME) => self.focus,
            _ => return Ok(Ignored),
        };
        if !enabled[action] {
            return Ok(Ignored);
        }
        let cmd = match action {
            PLAY if s.state == State::Playing => Command::Pause,
            PLAY => Command::Play,
            STOP => Command::Stop,
            MUTE => Command::Mute(!s.muted),
            FULL => return Ok(Fullscreen(!self.fullscreen.unwrap())),
            _ => {
                let mut slider = Slider::new(rect[action]).with_range(0, 1000);
                match e {
                    Event::Click { .. } => {
                        slider.update(e);
                    }
                    Event::KeyPress { keycode, .. } => {
                        let (value, step) = if action == VOLUME {
                            (s.volume as u64 * 10, 50)
                        } else {
                            (
                                s.position_ms.saturating_mul(1000) / s.duration_ms.unwrap(),
                                10,
                            )
                        };
                        slider.set_value(
                            if keycode == 0x4b {
                                value.saturating_sub(step)
                            } else {
                                value.saturating_add(step)
                            }
                            .min(1000) as u32,
                        )
                    }
                    _ => return Ok(Ignored),
                }
                if action == VOLUME {
                    Command::Volume((slider.value / 10) as u8)
                } else {
                    Command::Seek(
                        (s.duration_ms.unwrap() as u128 * slider.value as u128 / 1000) as u64,
                    )
                }
            }
        };
        controller.command(cmd)?;
        Ok(Changed)
    }
}
