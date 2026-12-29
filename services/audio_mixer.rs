//! Shared presentation for Control Panel and Vortex. No audio policy or worker.
use sun_font::{draw_text_vcenter, FontRole, TextStyle, Typography};
use sunlight_audiod::{
    lease::Lease,
    mixer::{GAIN, LIMIT, MUTE},
    AudioClient, AudioClientError,
};
use sunlight_ui::{
    image::IconImage,
    widgets::{Button, Slider},
    Canvas, Event, Point, Rect, Theme, VecText,
};

pub const MELODY: &[u8] = include_bytes!("../docs/icons/SunlightOS/apps/48/melody-mina.svg");
pub const RABBIT: &[u8] =
    include_bytes!("../docs/icons/SunlightOS/apps/scalable/rappid-rabbit.svg");
pub const SCENE: &[u8] = include_bytes!("../SunlightScene.sunapp/Resources/icon.svg");
const GENERIC: &[u8] = include_bytes!("../docs/icons/SunlightOS/mimetypes/32/audio-x-generic.svg");
const ROW: u32 = 54;

#[derive(Clone, Copy)]
struct Entry {
    key: Lease,
    name: &'static str,
    icon: &'static [u8],
    gain: u8,
    muted: bool,
    state: u8,
}

fn identity(words: [u64; 4]) -> (&'static str, &'static [u8]) {
    let mut image = [0; 24];
    for (dst, v) in image.chunks_exact_mut(8).zip(words) {
        dst.copy_from_slice(&v.to_le_bytes());
    }
    match image.split(|b| *b == 0).next().unwrap_or_default() {
        b"melody-mina" => ("Melody Myna", MELODY),
        b"sunlight-scene" => ("Scene", SCENE),
        b"rappid-rabbit" => ("Rapid Rabbit", RABBIT),
        b"sunlight-pulse" => ("PulseAudio", GENERIC),
        b"audioctl" => ("audioctl", GENERIC),
        _ => ("Audio", GENERIC),
    }
}

#[derive(Default)]
pub struct Mixer {
    entries: alloc::vec::Vec<Entry>,
    stamp: Option<[u64; 4]>,
    first: usize,
    focus: Option<Lease>,
    drag: Option<(Lease, Slider, u64)>,
    pub rtl: bool,
    preview_light: bool,
    fonts: sun_font::advanced::InputFonts,
}

impl Mixer {
    // Native qualification only. No settings writes or global key bindings.
    // Exercise the real surfaces where the session has no theme/locale switch.
    const PREVIEW: bool = option_env!("SUNLIGHT_AUDIO_MIXER_PREVIEW").is_some();

    pub fn theme<'a>(&self, session: &'a Theme) -> &'a Theme {
        static LIGHT: Theme = Theme::sunlight_light();
        if Self::PREVIEW && self.preview_light {
            &LIGHT
        } else {
            session
        }
    }

    // The basic UI font substitutes '?' for Persian. Keep shaping lazy and
    // scoped to the visible surface, with the toolkit's bounded glyph cache.
    pub fn button_font(&self) -> Option<sun_font::advanced::SizedFont<'_, 'static>> {
        self.rtl.then(|| self.fonts.sized(15))
    }

    pub fn draw_label(
        &self,
        canvas: &mut Canvas,
        text: &str,
        x: i32,
        y: i32,
        h: u32,
        style: &TextStyle,
    ) -> i32 {
        if self.rtl && !text.is_ascii() {
            let size = match style.role {
                FontRole::UiSmall => 15,
                FontRole::UiTitle => 19,
                _ => 16,
            };
            self.fonts
                .sized(size)
                .draw_vcenter(canvas, text, x, y, h, style.color)
        } else {
            draw_text_vcenter(canvas, text, x, y, h, style)
        }
    }

    pub fn attach(&mut self) {
        *self = Self::default();
        self.load_locale();
    }
    pub fn load_locale(&mut self) {
        if let Some(data) = sunlight_wallpaper::read_file_bytes(b"/etc/locale.conf", 1024) {
            self.rtl = sunlight_locale::parse_locale_conf(&data)
                .effective("LC_MESSAGES")
                .starts_with("fa");
        }
    }
    pub fn label(&self, en: &'static str, fa: &'static str) -> &'static str {
        if self.rtl {
            fa
        } else {
            en
        }
    }
    pub fn height(&self) -> u32 {
        30 + ROW * self.entries.len().max(1) as u32
    }
    pub fn refresh(&mut self) -> bool {
        let old = self.stamp;
        if self.snapshot().is_err() {
            self.stamp = None;
            self.entries.clear();
            self.focus = None;
            self.drag = None;
        }
        old != self.stamp
    }
    fn snapshot(&mut self) -> Result<(), AudioClientError> {
        let client = AudioClient::new();
        let stamp = client.mixer_stamp()?;
        if self.stamp == Some(stamp) {
            return Ok(());
        }
        let mut rows = alloc::vec::Vec::with_capacity(LIMIT);
        let mut after = 0;
        while rows.len() < LIMIT {
            let Some((key, _, _)) = client.next_stream(after)? else {
                break;
            };
            let bits = client.mixer_info(key, 0)?[2];
            let (name, icon) = identity(client.mixer_info(key, 2)?);
            rows.push(Entry {
                key,
                name,
                icon,
                gain: bits as u8,
                muted: bits & 256 != 0,
                state: (bits >> 16) as u8,
            });
            after = key.sequence;
        }
        if client.mixer_stamp()? != stamp {
            return Err(AudioClientError::Transport);
        }
        self.reconcile(rows);
        self.stamp = Some(stamp);
        Ok(())
    }
    fn reconcile(&mut self, rows: alloc::vec::Vec<Entry>) {
        self.entries = rows;
        if !self.entries.iter().any(|e| Some(e.key) == self.focus) {
            self.focus = None;
            self.drag = None;
        }
    }
    fn range(&self, p: Rect) -> (usize, usize) {
        let n = (p.h.saturating_sub(30) / ROW) as usize;
        (self.first.min(self.entries.len().saturating_sub(n)), n)
    }
    fn rects(&self, p: Rect, i: usize) -> [Rect; 4] {
        let y = p.y + 30 + (i as u32 * ROW) as i32;
        let mut r = [
            Rect::new(p.x + 8, y + 12, 28, 28),
            Rect::new(p.x + 44, y + 2, p.w.saturating_sub(172), 22),
            Rect::new(p.x + 44, y + 25, p.w.saturating_sub(172), 20),
            Rect::new(p.right() - 74, y + 12, 70, 28),
        ];
        if self.rtl {
            for b in &mut r {
                b.x = p.x + p.right() - b.right();
            }
        }
        r
    }
    pub fn draw(&self, c: &mut Canvas, t: &Theme, p: Rect) {
        let (start, n) = self.range(p);
        let title = self.label("Application mixer", "میکسر برنامه‌ها");
        let text = |c: &mut Canvas, s: &str, x, y, color| {
            self.draw_label(c, s, x, y, 22, &TextStyle::new(FontRole::UiSmall, color))
        };
        c.fill_rect(Rect::new(p.x, p.y, p.w, 1), t.border);
        text(
            c,
            title,
            if self.rtl { p.right() - 126 } else { p.x + 8 },
            p.y + 4,
            t.text,
        );
        if self.entries.len() > n {
            text(
                c,
                &alloc::format!("{}–{} / {}", start + 1, start + n, self.entries.len()),
                if self.rtl { p.x + 8 } else { p.right() - 86 },
                p.y + 4,
                t.text_dim,
            );
        }
        if self.entries.is_empty() {
            text(
                c,
                if self.stamp.is_none() {
                    self.label("Mixer unavailable", "میکسر در دسترس نیست")
                } else {
                    self.label("No active streams", "پخش فعالی وجود ندارد")
                },
                p.x + 8,
                p.y + 36,
                t.text_dim,
            );
        }
        let shaped = self.button_font();
        let font: &dyn VecText = match &shaped {
            Some(f) => f,
            None => &Typography::UI_SMALL,
        };
        for (i, e) in self.entries.iter().skip(start).take(n).enumerate() {
            let [icon, label, track, mute] = self.rects(p, i);
            if let Ok(img) = IconImage::parse(e.icon) {
                c.draw_icon(&img, icon);
            }
            let state = match e.state {
                1 => self.label("Playing", "پخش"),
                2 => self.label("Paused", "مکث"),
                3 => self.label("Draining", "پایان پخش"),
                4 => self.label("Ended", "پایان"),
                _ => self.label("Ready", "آماده"),
            };
            text(
                c,
                &alloc::format!("{} #{}", e.name, e.key.sequence),
                label.x,
                label.y,
                t.text,
            );
            text(
                c,
                state,
                if self.rtl { p.x + 8 } else { p.right() - 76 },
                label.y - 2,
                t.text_dim,
            );
            let mut slider = Slider::horizontal(track).with_value(e.gain as u32);
            slider.active = self.focus == Some(e.key);
            if let Some((key, drag, _)) = &self.drag {
                if *key == e.key {
                    slider.value = drag.value;
                }
            }
            slider.draw(c, t);
            text(
                c,
                &alloc::format!("{}%", slider.value),
                if self.rtl {
                    track.x - 46
                } else {
                    track.right() + 6
                },
                track.y,
                t.text,
            );
            Button::secondary(
                Rect::new(mute.x, mute.y + 12, mute.w, 26),
                if e.muted {
                    self.label("Unmute", "وصل")
                } else {
                    self.label("Mute", "قطع")
                },
            )
            .with_font(font)
            .draw(c, t);
        }
    }
    fn send(&mut self, key: Lease, op: u64, value: u64) {
        if AudioClient::new().control_stream(key, op, value).is_err() {
            self.drag = None;
            self.stamp = None;
        }
        // The captured thumb supplies intermediate feedback. Avoid a full
        // eight-stream snapshot on every motion. Confirm on release or error.
        if self.drag.is_none() {
            self.refresh();
        }
    }
    pub fn event(&mut self, event: Event, p: Rect) -> bool {
        if Self::PREVIEW && self.drag.is_none() {
            if let Event::KeyPress {
                keycode,
                pressed: true,
                ctrl: false,
                alt: false,
                super_key: false,
                ..
            } = event
            {
                match keycode {
                    0x43 => {
                        self.preview_light = !self.preview_light;
                        return true;
                    }
                    0x44 => {
                        self.rtl = !self.rtl;
                        return true;
                    }
                    _ => {}
                }
            }
        }
        let (start, n) = self.range(p);
        if n == 0 {
            return false;
        }
        if let Some((key, s, last)) = &mut self.drag {
            if matches!(
                event,
                Event::MouseMove { .. } | Event::MouseUp { button: 0, .. }
            ) {
                let changed = s.update(event);
                let now = sunlight_ipc::monotonic_millis();
                if !s.dragging || (changed && now.saturating_sub(*last) >= 50) {
                    let (key, value) = (*key, s.value);
                    *last = now;
                    if !s.dragging {
                        self.drag = None;
                    }
                    self.send(key, GAIN, value as u64);
                }
                return true;
            }
        }
        match event {
            Event::FocusChanged { focused: false } => {
                self.drag = None;
                self.focus = None;
            }
            Event::MouseWheel { x, y, delta } if p.contains(Point::new(x, y)) => {
                self.first = start
                    .saturating_add_signed(delta.signum() as isize)
                    .min(self.entries.len().saturating_sub(n));
                self.focus = None;
                self.drag = None;
                return true;
            }
            Event::MouseDown { x, y, button: 0 } => {
                self.focus = None;
                for (i, e) in self.entries.iter().skip(start).take(n).copied().enumerate() {
                    let [_, _, track, mute] = self.rects(p, i);
                    if Rect::new(mute.x, mute.y + 12, mute.w, 26).contains(Point::new(x, y)) {
                        self.focus = Some(e.key);
                        self.send(e.key, MUTE, (!e.muted) as u64);
                        return true;
                    }
                    let mut s = Slider::horizontal(track);
                    if s.update(event) {
                        self.focus = Some(e.key);
                        let value = s.value;
                        self.drag = Some((e.key, s, sunlight_ipc::monotonic_millis()));
                        self.send(e.key, GAIN, value as u64);
                        return true;
                    }
                }
            }
            Event::KeyPress {
                keycode,
                pressed: true,
                ctrl: false,
                alt: false,
                super_key: false,
                ..
            } if !self.entries.is_empty() => {
                let current = self.entries.iter().position(|e| Some(e.key) == self.focus);
                if matches!(keycode, 0x48 | 0x50) {
                    let idx = current.map_or(start, |i| {
                        if keycode == 0x48 {
                            i.saturating_sub(1)
                        } else {
                            (i + 1).min(self.entries.len() - 1)
                        }
                    });
                    self.first = start.min(idx).max((idx + 1).saturating_sub(n));
                    self.focus = Some(self.entries[idx].key);
                    return true;
                }
                if let Some(i) = current {
                    let e = self.entries[i];
                    match keycode {
                        0x4b => self.send(e.key, GAIN, e.gain.saturating_sub(5) as u64),
                        0x4d => self.send(e.key, GAIN, (e.gain + 5).min(100) as u64),
                        0x39 => self.send(e.key, MUTE, (!e.muted) as u64),
                        _ => {
                            self.focus = None;
                            return false;
                        }
                    }
                    return true;
                }
            }
            _ => {}
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn row(sequence: u64) -> Entry {
        Entry {
            key: Lease {
                service: 17,
                sequence,
            },
            name: "Melody Myna",
            icon: MELODY,
            gain: 40,
            muted: false,
            state: 1,
        }
    }
    #[test]
    fn drag_never_follows_a_recycled_sequence() {
        let mut m = Mixer::default();
        let old = row(1);
        m.focus = Some(old.key);
        m.drag = Some((old.key, Slider::new(Rect::default()), 0));
        m.reconcile(alloc::vec![row(2), old]);
        assert_eq!(m.focus, Some(old.key));
        let mut replacement = old;
        replacement.key.service += 1;
        m.reconcile(alloc::vec![replacement]);
        assert!(m.drag.is_none() && m.focus.is_none());
    }
    #[test]
    fn all_eight_rows_scroll_and_render_in_both_directions() {
        let mut m = Mixer::default();
        m.reconcile((1..=8).map(row).collect());
        for rtl in [false, true] {
            m.rtl = rtl;
            m.first = 0;
            let p = Rect::new(0, 0, 320, 192);
            for _ in 0..8 {
                assert!(m.event(
                    Event::MouseWheel {
                        x: 3,
                        y: 7,
                        delta: 120
                    },
                    p
                ));
            }
            assert_eq!(m.range(p), (5, 3));
            for i in 0..3 {
                let [icon, _, track, mute] = m.rects(p, i);
                assert_eq!(icon.x > mute.x, rtl);
                assert!(track.w > 100 && track.bottom() <= p.bottom());
            }
            for t in [Theme::sunlight_light(), Theme::sunlight_dark()] {
                let mut pixels = alloc::vec![0;320*192];
                m.draw(&mut Canvas::new(&mut pixels, 320, 320, 192), &t, p);
                assert!(pixels.contains(&t.border.0));
            }
        }
    }
    #[test]
    fn persian_labels_use_shaped_glyphs() {
        let m = Mixer {
            rtl: true,
            ..Mixer::default()
        };
        let render = |text: &str| {
            let mut pixels = alloc::vec![0; 128 * 32];
            m.draw_label(
                &mut Canvas::new(&mut pixels, 128, 128, 32),
                text,
                4,
                0,
                32,
                &TextStyle::new(FontRole::UiSmall, Theme::sunlight_dark().text),
            );
            pixels
        };
        let sound = render("صدا");
        assert!(sound.iter().any(|&pixel| pixel != 0));
        assert!(sound != render("???"));
        assert!(sound != render("قطع"));
    }

    #[test]
    fn unknown_images_cannot_select_an_application_icon() {
        assert_eq!(identity([u64::MAX; 4]).1, GENERIC);
        assert_eq!(identity([0; 4]).1, GENERIC);
    }
}
