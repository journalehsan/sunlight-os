//! Smart Bar controller. Display ticks sample the kernel's wake sequence.
//! Only a new edge or a failed discovery can initiate a directory scan.
use super::*;
use sunlight_media_session::{
    self as bus,
    native::{provider::now_us, thumbnail::SIDE, Client},
    Artwork, Command, LoopStatus, PlaybackStatus, Sessions, Snapshot,
};

const TRACE: bool = option_env!("SUNLIGHT_UI_AUDIO_DIAGNOSTICS").is_some();
const PREF: &str = ".config/vortex-shell/media";
const GOLD: Color = Color::rgb(248, 183, 65);

struct Player {
    snapshot: Snapshot,
    name: String,
    icon: Option<IconImage>,
}

impl Player {
    fn new(snapshot: Snapshot, image: [u8; 24]) -> Self {
        let end = image.iter().position(|b| *b == 0).unwrap_or(image.len());
        let fallback = snapshot.identity();
        let (_, name, key) = libc::sunapp_catalog::embedded_brand(&image[..end]).unwrap_or((
            "",
            fallback.as_str(),
            "",
        ));
        let svg: Option<&'static [u8]> = match key {
            "melody-mina" => Some(app_icons::MELODY_MINA_REGULAR),
            "rappid-rabbit" => Some(app_icons::RABBIT_REGULAR),
            "Resources/icon.svg" => Some(include_bytes!(
                "../../../SunlightScene.sunapp/Resources/icon.svg"
            )),
            _ => None,
        };
        Self {
            name: name.into(),
            icon: svg.and_then(|s| IconImage::parse(s).ok()),
            snapshot,
        }
    }
    fn icon(&self, c: &mut Canvas, r: Rect, t: &Theme) {
        if let Some(icon) = &self.icon {
            c.draw_icon(icon, r)
        } else {
            draw_generic_app_icon(c, r, t.panel_alt, t.border)
        }
    }
    fn id(&self) -> u64 {
        self.snapshot.handle.id
    }
    fn playing(&self) -> bool {
        self.snapshot.state.status == PlaybackStatus::Playing
    }
    fn symbol(&self) -> Symbol {
        match self.snapshot.state.status {
            PlaybackStatus::Playing => Symbol::Play,
            PlaybackStatus::Paused => Symbol::Pause,
            PlaybackStatus::Stopped => Symbol::Stop,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Action {
    Send(Command),
    Seek,
    Volume,
    Focus,
    Select(u64),
    Page,
    Compact,
    Appearance,
}
#[derive(Clone, Copy)]
struct Target {
    rect: Rect,
    action: Action,
}
#[derive(Clone, Copy)]
struct Drag {
    target: Target,
    id: u64,
    track: u64,
    fraction: f64,
}
impl Drag {
    fn update(&mut self, x: i32) {
        let r = self.target.rect;
        self.fraction = ((x - r.x) as f64 / r.w.max(1) as f64).clamp(0., 1.);
    }
    fn command(self, s: &Snapshot) -> Option<Command> {
        if self.id != s.handle.id || self.track != s.state.metadata.track {
            return None;
        }
        match self.target.action {
            Action::Seek => Some(Command::SetPosition(
                self.track,
                (self.fraction * s.state.metadata.duration? as f64) as i64,
            )),
            Action::Volume => Some(Command::SetVolume(self.fraction)),
            _ => None,
        }
    }
}

#[derive(Default)]
pub(super) struct Media {
    client: Client,
    players: Vec<Player>,
    sequence: Option<u64>,
    retry: Option<u64>,
    manual: Option<u64>,
    pub open: bool,
    pub hidden: bool,
    light: bool,
    compact: bool,
    page: usize,
    targets: Vec<Target>,
    drag: Option<Drag>,
    pressed: Option<(u64, u64, Action)>,
    hover: Option<usize>,
    focus: Option<usize>,
    art: Option<RgbaImage>,
    load_art: bool,
    error_until: u64,
    progress: (i64, u32),
    opened: Option<u64>,
    edge: Option<u64>,
    sent: Option<(bus::Handle, u64)>,
}
impl Media {
    pub fn new() -> Self {
        let mode = sunlight_wallpaper::preference(PREF)
            .ok()
            .flatten()
            .unwrap_or_default();
        let mode = core::str::from_utf8(&mode).unwrap_or("").trim();
        Self {
            hidden: mode == "hidden",
            compact: mode == "compact",
            ..Self::default()
        }
    }
    pub fn toggle_visibility(&mut self) {
        self.hidden = !self.hidden;
        if self.hidden {
            self.close()
        }
        self.persist();
    }
    fn persist(&self) {
        let mode: &[u8] = if self.hidden {
            b"hidden"
        } else if self.compact {
            b"compact"
        } else {
            b"title"
        };
        let _ = sunlight_wallpaper::save_preference(PREF, mode);
    }
    fn active(&self) -> Option<&Player> {
        self.players.iter().max_by_key(|p| {
            (
                Some(p.id()) == self.manual,
                p.playing(),
                p.snapshot.state.sampled_at,
                p.id(),
            )
        })
    }
    fn key(&self) -> Option<(u64, u64)> {
        self.active()
            .map(|p| (p.id(), p.snapshot.state.metadata.track))
    }
    pub fn close(&mut self) {
        self.open = false;
        self.opened = None;
        self.edge = None;
        self.sent = None;
        self.art = None;
        self.drag = None;
        self.hover = None;
        self.focus = None;
        self.pressed = None;
        self.targets.clear();
        self.page = 0;
    }
    fn switch(&mut self) {
        self.art = None;
        self.load_art = true;
        self.drag = None;
        self.pressed = None;
        self.error_until = 0;
        self.focus = None;
        self.hover = None;
        self.targets.clear();
    }
    pub fn toggle(&mut self) {
        if self.open {
            self.close()
        } else if self.active().is_some() && !self.hidden {
            self.open = true;
            if TRACE {
                self.opened = Some(now_us())
            }
            self.switch()
        }
    }
    fn scan(&mut self) -> bus::Result<()> {
        self.client.subscribe()?;
        let mut after = 0;
        let mut entries = Vec::new();
        while let Some(h) = self.client.enumerate(after)? {
            if h.id <= after || entries.len() >= 16 {
                return Err(bus::Error::Conflict);
            }
            after = h.id;
            let s = if let Some(old) = self.players.iter().find(|p| p.snapshot.handle == h) {
                old.snapshot.clone()
            } else {
                self.client.snapshot(h)?
            };
            entries.push(Player::new(s, self.client.image(h)?));
        }
        self.players = entries;
        if !self.players.iter().any(|p| Some(p.id()) == self.manual) {
            self.manual = None
        }
        self.page = self.page.min(self.players.len().saturating_sub(1) / 3);
        Ok(())
    }
    fn indicator(&self) -> Option<(PlaybackStatus, String)> {
        if self.hidden {
            return None;
        }
        let p = self.active()?;
        Some((
            p.snapshot.state.status,
            if self.compact {
                String::new()
            } else {
                p.snapshot.state.metadata.title.as_str().into()
            },
        ))
    }
    pub fn tick(&mut self, now: u64) -> bool {
        let seq = sunlight_ipc::bus_peer::sequence();
        let mut dirty = false;
        if self.sequence != Some(seq) || self.retry.is_some_and(|t| t <= now) {
            if TRACE && self.open {
                self.edge = Some(now_us())
            }
            let previous = self.indicator();
            let art = self.active().map(|p| p.snapshot.state.metadata.artwork);
            let key = self.key();
            self.sequence = Some(seq);
            let retrying = self.retry.take().is_some();
            match self.scan() {
                Ok(()) => {}
                Err(bus::Error::Missing | bus::Error::Conflict) => {
                    self.retry = Some(now + 100);
                    return false;
                }
                Err(_) => {
                    self.players.clear();
                    self.retry = Some(if retrying { u64::MAX } else { now + 500 });
                }
            }
            dirty = self.open || previous != self.indicator();
            if key != self.key() || art != self.active().map(|p| p.snapshot.state.metadata.artwork)
            {
                self.switch()
            }
            if self.players.is_empty() {
                self.close()
            }
            self.load_art = self.art.is_none();
        }
        if !self.open {
            return dirty;
        }
        if self.load_art {
            self.load_art = false;
            if let Some(h) = self
                .active()
                .filter(|p| {
                    matches!(
                        p.snapshot.state.metadata.artwork,
                        Artwork::EmbeddedCover | Artwork::Film
                    )
                })
                .map(|p| p.snapshot.handle)
            {
                let start = if TRACE { now_us() } else { 0 };
                if let Ok(t) = self.client.thumbnail(h) {
                    self.art = Some(RgbaImage {
                        width: SIDE as u32,
                        height: SIDE as u32,
                        pixels: t.pixels().collect(),
                    });
                    if TRACE {
                        debug_log(&alloc::format!(
                            "[VORTEX-MEDIA] thumbnail_read_us={}\n",
                            now_us() - start
                        ))
                    }
                    dirty = true;
                }
            }
        }
        if self.error_until != 0 && now >= self.error_until {
            self.error_until = 0;
            dirty = true
        }
        if let Some(p) = self.active().filter(|p| p.playing() && self.drag.is_none()) {
            let s = &p.snapshot.state;
            let pos = s.position_at(now_us());
            let next = (
                pos / 1_000_000,
                (fraction(pos, s.metadata.duration) * 304.) as u32,
            );
            if self.progress != next {
                self.progress = next;
                dirty = true
            }
        }
        dirty
    }
    fn send(&mut self, c: Command) {
        let Some(p) = self.active() else { return };
        let id = p.id();
        let accepted = p.snapshot.state.authorize(c);
        let h = p.snapshot.handle;
        let start = if TRACE { now_us() } else { 0 };
        if accepted.and_then(|c| self.client.send(id, c)).is_err() {
            self.error_until = monotonic_millis() + 2000;
            self.retry = Some(0);
        } else {
            if TRACE {
                self.sent = Some((h, start));
                debug_log(&alloc::format!(
                    "[VORTEX-MEDIA] send_us={} cmd={:?}\n",
                    now_us() - start,
                    c
                ));
            }
            self.error_until = 0
        }
    }
    pub fn keypress(&mut self, code: u8) {
        self.send(match code {
            0x10 => Command::Previous,
            0x19 => Command::Next,
            0x22 => Command::PlayPause,
            0x24 => Command::Stop,
            _ => return,
        });
    }
}
fn fraction(pos: i64, d: Option<i64>) -> f64 {
    d.filter(|v| *v > 0)
        .map_or(0., |v| (pos as f64 / v as f64).clamp(0., 1.))
}
fn time(us: i64) -> String {
    let seconds = us.max(0) / 1_000_000;
    alloc::format!("{}:{:02}", seconds / 60, seconds % 60)
}
fn label(c: &mut Canvas, r: Rect, text: &str, role: FontRole, ink: Color) {
    let mut fitted = String::from(text);
    if measure_text(&fitted, role).w > r.w {
        while fitted.pop().is_some()
            && measure_text(&fitted, role).w + measure_text("…", role).w > r.w
        {}
        fitted.push('…');
    }
    draw_text_vcenter(c, &fitted, r.x, r.y, r.h, &TextStyle::new(role, ink));
}

impl VortexShell {
    pub(super) fn media_indicator(&mut self, c: &mut Canvas, t: &Theme, right: i32, y: i32) {
        self.top_panel_item_zones[TOP_ITEM_MEDIA] = Rect::new(0, 0, 0, 0);
        let room = right - self.brand_zone.right() - 8;
        if room < 24 || self.media.hidden {
            return;
        }
        let Some(p) = self.media.active() else { return };
        let title = p.snapshot.state.metadata.title.as_str();
        let width = if room >= 112 && !self.media.compact && !title.is_empty() {
            (measure_text(title, FontRole::UiSmall).w + 30).min(room.min(150) as u32)
        } else {
            24
        };
        let r = Rect::new(right - width as i32, y, width, TOP_ICON_BTN);
        self.top_panel_item_zones[TOP_ITEM_MEDIA] = r;
        draw_top_panel_item_bg(
            c,
            r,
            t,
            self.top_panel_hover == Some(TOP_ITEM_MEDIA),
            self.top_panel_focus == Some(TOP_ITEM_MEDIA),
            self.media.open,
        );
        draw_shell_symbol(
            c,
            p.symbol(),
            Rect::new(r.x, y, 24, 24),
            16,
            if p.playing() { t.accent } else { t.text_muted },
        );
        if width > 24 {
            label(
                c,
                Rect::new(r.x + 24, y, width - 30, 24),
                title,
                FontRole::UiSmall,
                t.text,
            )
        }
    }
    pub(super) fn media_rect(&self) -> Rect {
        let w = 336.min(self.screen_w.saturating_sub(16));
        let x = (self.top_panel_item_zones[TOP_ITEM_MEDIA].right() - w as i32)
            .clamp(8, (self.screen_w as i32 - w as i32 - 8).max(8));
        let y = top_bar_rect(self.screen_w, self.top_panel_presentation).bottom() + 8;
        let rows = if self.media.players.len() > 1 {
            self.media.players.len().min(3)
        } else {
            0
        };
        let vol = self
            .media
            .active()
            .is_some_and(|p| p.snapshot.state.can.control && p.snapshot.state.can.volume);
        Rect::new(x, y, w, 222 + if vol { 36 } else { 0 } + rows as u32 * 36)
    }
}

fn rail(c: &mut Canvas, r: Rect, f: f64, enabled: bool, t: &Theme) {
    let track = Rect::new(r.x, r.y + 10, r.w, 4);
    c.fill_rounded_rect(track, 2, t.border);
    let w = (r.w as f64 * f.clamp(0., 1.)) as u32;
    if w > 0 {
        c.fill_rounded_rect(Rect::new(track.x, track.y, w, 4), 2, GOLD)
    }
    if enabled {
        c.fill_rounded_rect(Rect::new(r.x + w as i32 - 5, r.y + 7, 10, 10), 5, t.text)
    }
}
impl Media {
    pub fn draw(&mut self, c: &mut Canvas, t: &Theme, panel: Rect, can_focus: bool) {
        let Some(p) = self.active() else { return };
        let s = &p.snapshot.state;
        let m = &s.metadata;
        let x = panel.x + 16;
        let y = panel.y;
        let w = panel.w.saturating_sub(32);
        let right = x + w as i32;
        let mid = x + w as i32 / 2;
        let mut targets = Vec::with_capacity(14);
        let mut button = |c: &mut Canvas, r: Rect, a: Action, selected: bool| {
            let index = targets.len();
            targets.push(Target { rect: r, action: a });
            if selected || self.hover == Some(index) || self.focus == Some(index) {
                c.fill_rounded_rect(
                    r,
                    7,
                    if self.focus == Some(index) {
                        t.border
                    } else {
                        t.panel_alt
                    },
                );
            }
        };
        c.fill_material(
            panel,
            sunlight_ui::Material::for_role(sunlight_ui::SurfaceRole::PopupOrMenu, t)
                .with_radius(8),
        );
        if can_focus {
            button(
                c,
                Rect::new(x - 5, y + 7, w.saturating_sub(144), 32),
                Action::Focus,
                false,
            )
        }
        p.icon(c, Rect::new(x, y + 12, 22, 22), t);
        label(
            c,
            Rect::new(x + 30, y + 8, w.saturating_sub(174), 30),
            &p.name,
            FontRole::UiMedium,
            t.text,
        );
        let appearance = Rect::new(right - 94, y + 9, 28, 28);
        button(c, appearance, Action::Appearance, self.light);
        draw_shell_symbol(c, Symbol::Sun, appearance, 18, t.text_muted);
        let mode = Rect::new(right - 62, y + 9, 66, 28);
        button(c, mode, Action::Compact, false);
        label(
            c,
            mode.inset(4),
            if self.compact {
                "Show title"
            } else {
                "Icon only"
            },
            FontRole::UiSmall,
            t.text_muted,
        );
        if self.players.len() > 3 {
            let r = Rect::new(right - 143, y + 9, 46, 28);
            button(c, r, Action::Page, true);
            label(
                c,
                r.inset(4),
                &alloc::format!("{}/{} ›", self.page + 1, self.players.len().div_ceil(3)),
                FontRole::UiSmall,
                t.text,
            );
        }
        let cover = Rect::new(x, y + 49, 64, 64);
        c.fill_rounded_rect(cover, 8, t.panel_alt);
        if let Some(img) = &self.art {
            c.draw_rgba_image(img, cover)
        } else {
            draw_shell_symbol(
                c,
                if s.kind == bus::Kind::Audio {
                    Symbol::Music
                } else {
                    Symbol::Videos
                },
                cover,
                20,
                t.text_muted,
            )
        }
        let info = |dy| Rect::new(x + 78, y + dy, w.saturating_sub(78), 21);
        let metadata = !m.artist.is_empty() || !m.album.is_empty();
        label(
            c,
            info(if metadata { 49 } else { 58 }),
            &m.title,
            FontRole::UiBold,
            t.text,
        );
        label(c, info(71), &m.artist, FontRole::UiRegular, t.text_muted);
        label(c, info(92), &m.album, FontRole::UiSmall, t.text_muted);
        let seek = Rect::new(x, y + 121, w, 24);
        let preview = |a| {
            self.drag
                .filter(|d| d.target.action == a)
                .map(|d| d.fraction)
        };
        let can_seek = m.duration.is_some_and(|d| d > 0)
            && s.authorize(Command::SetPosition(m.track, 0)).is_ok();
        let pos = preview(Action::Seek).map_or_else(
            || s.position_at(now_us()),
            |f| (m.duration.unwrap_or_default() as f64 * f) as i64,
        );
        if m.duration.is_some() {
            if can_seek {
                button(c, seek, Action::Seek, false)
            }
            rail(c, seek, fraction(pos, m.duration), can_seek, t);
        }
        label(
            c,
            Rect::new(x, y + 142, 70, 20),
            &time(pos),
            FontRole::UiSmall,
            t.text_muted,
        );
        if let Some(total) = m.duration {
            let end = time(total);
            label(
                c,
                Rect::new(
                    right - measure_text(&end, FontRole::UiSmall).w as i32,
                    y + 142,
                    70,
                    20,
                ),
                &end,
                FontRole::UiSmall,
                t.text_muted,
            )
        }
        let state = if self.error_until != 0 {
            "Control unavailable"
        } else if self.drag.is_some_and(|d| d.target.action == Action::Seek) {
            "Seek to"
        } else {
            match s.status {
                PlaybackStatus::Playing => "Playing",
                PlaybackStatus::Paused => "Paused",
                PlaybackStatus::Stopped => "Stopped",
            }
        };
        label(
            c,
            Rect::new(
                mid - measure_text(state, FontRole::UiSmall).w as i32 / 2,
                y + 142,
                130,
                20,
            ),
            state,
            FontRole::UiSmall,
            t.text_muted,
        );
        let toggle = if p.playing() {
            Command::Pause
        } else {
            Command::Play
        };
        for (dx, cmd, icon) in [
            (-54, Command::Previous, Symbol::PreviousTrack),
            (
                0,
                toggle,
                if p.playing() {
                    Symbol::Pause
                } else {
                    Symbol::Play
                },
            ),
            (54, Command::Next, Symbol::NextTrack),
        ] {
            if s.authorize(cmd).is_err() {
                continue;
            }
            let r = Rect::new(mid + dx - 21, y + 167, 42, 42);
            button(c, r, Action::Send(cmd), false);
            if dx == 0 {
                c.fill_rounded_rect(r, 21, GOLD)
            }
            draw_shell_symbol(
                c,
                icon,
                r,
                if dx == 0 { 20 } else { 18 },
                if dx == 0 {
                    Color::rgb(38, 30, 17)
                } else {
                    t.text
                },
            );
        }
        let (next, repeat) = match s.looping {
            LoopStatus::None => (LoopStatus::Playlist, "Repeat"),
            LoopStatus::Playlist => (LoopStatus::Track, "Repeat all"),
            LoopStatus::Track => (LoopStatus::None, "Repeat 1"),
        };
        for (left, cmd, text, on) in [
            (x - 5, Command::SetShuffle(!s.shuffle), "Shuffle", s.shuffle),
            (
                right - 66,
                Command::SetLoopStatus(next),
                repeat,
                s.looping != LoopStatus::None,
            ),
        ] {
            if s.authorize(cmd).is_ok() {
                let r = Rect::new(left, y + 172, 71, 32);
                button(c, r, Action::Send(cmd), on);
                label(
                    c,
                    r.inset(5),
                    text,
                    FontRole::UiSmall,
                    if on { t.accent } else { t.text_muted },
                );
            }
        }
        let mut row = y + 216;
        if s.authorize(Command::SetVolume(1.)).is_ok() {
            let volume = preview(Action::Volume).unwrap_or(s.volume);
            draw_shell_symbol(
                c,
                Symbol::Volume,
                Rect::new(x, row, 20, 24),
                18,
                t.text_muted,
            );
            let slider = Rect::new(x + 32, row, w.saturating_sub(82), 24);
            button(c, slider, Action::Volume, false);
            rail(c, slider, volume, true, t);
            label(
                c,
                Rect::new(right - 37, row, 40, 24),
                &alloc::format!("{:.0}%", volume * 100.),
                FontRole::UiSmall,
                t.text,
            );
            row += 36;
        }
        if self.players.len() > 1 {
            for (i, item) in self.players.iter().enumerate().skip(self.page * 3).take(3) {
                let r = Rect::new(x - 6, row, w + 12, 32);
                button(c, r, Action::Select(item.id()), item.id() == p.id());
                item.icon(c, Rect::new(x, row + 6, 20, 20), t);
                let title = &item.snapshot.state.metadata.title;
                label(
                    c,
                    Rect::new(x + 28, row, w.saturating_sub(60), 32),
                    &alloc::format!(
                        "{}   {}",
                        i + 1,
                        if title.is_empty() {
                            item.name.as_str()
                        } else {
                            title.as_str()
                        }
                    ),
                    FontRole::UiRegular,
                    t.text,
                );
                draw_shell_symbol(
                    c,
                    item.symbol(),
                    Rect::new(right - 22, row, 22, 32),
                    16,
                    if item.id() == p.id() {
                        t.accent
                    } else {
                        t.text_muted
                    },
                );
                row += 36;
            }
        }
        let h = p.snapshot.handle;
        self.targets = targets;
        if TRACE {
            let at = now_us();
            if let Some(start) = self.opened.take() {
                debug_log(&alloc::format!(
                    "[VORTEX-MEDIA] open_draw_us={}\n",
                    at - start
                ))
            }
            if let Some(start) = self.edge.take() {
                debug_log(&alloc::format!(
                    "[VORTEX-MEDIA] edge_draw_us={} rev={}\n",
                    at - start,
                    h.revision
                ))
            }
            if let Some((old, start)) = self.sent {
                if old.id == h.id && old.revision < h.revision {
                    self.sent = None;
                    debug_log(&alloc::format!(
                        "[VORTEX-MEDIA] command_revision_draw_us={}\n",
                        at - start
                    ));
                }
            }
        }
    }
}

impl VortexShell {
    fn media_window(&self) -> Option<u64> {
        let owner = self.media.active()?.snapshot.owner;
        self.window_snapshots
            .iter()
            .find(|w| w.owner_pid == owner.pid && w.window_type == ShellWindowType::Normal)
            .map(|w| w.id)
    }
    pub(super) fn draw_media(&mut self, c: &mut Canvas, t: &Theme) {
        let light = Theme::sunlight_light();
        let theme = if self.media.light { &light } else { t };
        self.media
            .draw(c, theme, self.media_rect(), self.media_window().is_some());
    }
    fn media_action(&mut self, a: Action) {
        match a {
            Action::Send(cmd) => self.media.send(cmd),
            Action::Select(id) => {
                self.media.manual = Some(id);
                self.media.switch()
            }
            Action::Page => {
                self.media.page = (self.media.page + 1) % self.media.players.len().div_ceil(3)
            }
            Action::Compact => {
                self.media.compact = !self.media.compact;
                self.media.persist();
            }
            Action::Appearance => self.media.light = !self.media.light,
            Action::Focus => {
                if let (Some(win), Some(p)) = (self.media_window(), self.media.active()) {
                    // SunBus authenticates the address-space generation. A PID
                    // liveness check alone cannot establish session ownership.
                    let (h, owner) = (p.snapshot.handle, p.snapshot.owner);
                    if self
                        .media
                        .client
                        .snapshot(h)
                        .is_ok_and(|s| s.owner == owner)
                        && self.refresh_window_snapshots().is_some()
                        && self.media_window() == Some(win)
                    {
                        // Display raises and repaints before replying. Its reply may
                        // miss the dock deadline even after the raise succeeded.
                        self.media.close();
                        let _ = self.activate_running_window(win, monotonic_millis());
                    } else {
                        self.media.error_until = monotonic_millis() + 2000;
                        self.media.retry = Some(0);
                    }
                }
            }
            _ => {}
        }
    }
    pub(super) fn media_event(&mut self, event: Event) -> Option<bool> {
        if let Event::KeyPress {
            keycode,
            extended,
            pressed,
            ..
        } = event
        {
            if sunlight_ipc::is_media_key(keycode, extended) {
                if pressed {
                    self.media.keypress(keycode)
                }
                return Some(self.media.open);
            }
        }
        if !self.media.open {
            return None;
        }
        let panel = self.media_rect();
        let media = &mut self.media;
        let (id, track) = media.key()?;
        let hit = |x, y| {
            media
                .targets
                .iter()
                .position(|v| v.rect.contains(Point::new(x, y)))
        };
        match event {
            Event::MouseDown { x, y, button: 0 } => {
                media.pressed = None;
                if let Some(index) = hit(x, y) {
                    let target = media.targets[index];
                    if matches!(target.action, Action::Seek | Action::Volume) {
                        let mut d = Drag {
                            target,
                            id,
                            track,
                            fraction: 0.,
                        };
                        d.update(x);
                        media.drag = Some(d);
                    } else {
                        media.pressed = Some((id, track, target.action))
                    }
                }
            }
            Event::MouseMove { x, y } => {
                if let Some(d) = media.drag.as_mut() {
                    d.update(x)
                } else {
                    let v = hit(x, y);
                    if media.hover == v {
                        return Some(false);
                    }
                    media.hover = v;
                }
            }
            Event::MouseUp { x, button: 0, .. } | Event::Click { x, .. }
                if media.drag.is_some() =>
            {
                if let Some(mut d) = media.drag.take() {
                    d.update(x);
                    if let Some(cmd) = d.command(&media.active()?.snapshot) {
                        media.send(cmd)
                    }
                } else {
                    return Some(false);
                }
            }
            Event::Click { x, y } => {
                if !panel.contains(Point::new(x, y)) {
                    media.close()
                } else if let Some(i) = hit(x, y) {
                    let action = media.targets[i].action;
                    if media.pressed.take() == Some((id, track, action)) {
                        self.media_action(action)
                    }
                }
            }
            Event::Key('\n') => {
                if let Some(target) = media.focus.and_then(|i| media.targets.get(i)).copied() {
                    self.media_action(target.action);
                }
            }
            Event::KeyPress {
                keycode,
                pressed: true,
                ..
            } => match keycode {
                1 => media.close(),
                0x39 => media.send(Command::PlayPause),
                0xf | 0x48 | 0x50 if !media.targets.is_empty() => {
                    let n = media.targets.len();
                    media.focus = Some(
                        (media
                            .focus
                            .unwrap_or(if keycode == 0x48 { 0 } else { n - 1 })
                            + if keycode == 0x48 { n - 1 } else { 1 })
                            % n,
                    );
                }
                0x1c | 0x4b | 0x4d => {
                    let a = media.targets.get(media.focus?)?.action;
                    let delta = if keycode == 0x4b { -1 } else { 1 };
                    match a {
                        Action::Seek if keycode != 0x1c => {
                            media.send(Command::Seek(delta * 5_000_000))
                        }
                        Action::Volume if keycode != 0x1c => media.send(Command::SetVolume(
                            (media.active()?.snapshot.state.volume + delta as f64 * 0.05)
                                .clamp(0., 1.),
                        )),
                        _ if keycode == 0x1c => self.media_action(a),
                        _ => return Some(false),
                    }
                }
                _ => return None,
            },
            Event::FocusChanged { focused: false } | Event::Key('\x1b') => media.close(),
            _ => return None,
        }
        Some(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn player(id: u64, playing: bool, sampled_at: u64) -> Player {
        Player {
            icon: None,
            name: String::new(),
            snapshot: Snapshot {
                handle: bus::Handle { id, revision: 1 },
                owner: bus::Owner {
                    pid: id,
                    generation: 1,
                    account_session: 1,
                    epoch: 1,
                },
                state: bus::State {
                    status: if playing {
                        PlaybackStatus::Playing
                    } else {
                        PlaybackStatus::Paused
                    },
                    sampled_at,
                    metadata: bus::Metadata {
                        track: id,
                        duration: Some(10_000_000),
                        ..Default::default()
                    },
                    ..Default::default()
                },
            },
        }
    }
    #[test]
    fn pin_beats_recency_and_playback_until_removed() {
        let mut m = Media::default();
        assert_eq!(m.indicator(), None);
        m.players = alloc::vec![player(1, true, 1), player(2, false, 4), player(3, true, 3)];
        assert_eq!(m.key(), Some((3, 3)));
        m.manual = Some(2);
        assert_eq!(m.key(), Some((2, 2)));
        m.players.remove(1);
        assert_eq!(m.key(), Some((3, 3)));
        m.players.clear();
        assert!(m.indicator().is_none());
    }
    #[test]
    fn preview_is_bound_to_registration_and_track() {
        let mut drag = Drag {
            target: Target {
                action: Action::Seek,
                rect: Rect::new(30, 0, 200, 24),
            },
            id: 1,
            track: 1,
            fraction: 0.,
        };
        let mut p = player(1, true, 1);
        drag.update(80);
        assert_eq!(
            drag.command(&p.snapshot),
            Some(Command::SetPosition(1, 2_500_000))
        );
        drag.update(900);
        assert_eq!(
            drag.command(&p.snapshot),
            Some(Command::SetPosition(1, 10_000_000))
        );
        p.snapshot.handle.id = 2;
        assert_eq!(drag.command(&p.snapshot), None);
        p.snapshot.handle.id = 1;
        p.snapshot.state.metadata.track = 3;
        assert_eq!(drag.command(&p.snapshot), None);
    }
    #[test]
    fn extended_only() {
        for key in [0x10, 0x19, 0x22, 0x24] {
            assert!(sunlight_ipc::is_media_key(key, true));
            assert!(!sunlight_ipc::is_media_key(key, false));
        }
        assert!(!sunlight_ipc::is_media_key(0x38, true));
    }
}
