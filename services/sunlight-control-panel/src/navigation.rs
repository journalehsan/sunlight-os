use super::*;
use sunlight_icons::{monitor::*, Provider, Symbol};
use Page::*;

pub const RAIL: u32 = 210;
const PAGES: &[(Page, &str, Symbol)] = &[
    (Grid, "Overview", Overview_18),
    (Wallpaper, "Wallpaper", Display_16),
    (Notifications, "Notifications", Services_16),
    (Mouse, "Mouse", Settings_18),
    (Keyboard, "Keyboard", Settings_18),
    (Monitor, "Display", Display_16),
    (Sound, "Sound", Volume_16),
    (Network, "Network", Network_16),
    (PowerThermal, "Power & Thermal", Power_16),
    (DateTime, "Date & Time", Clock_16),
    (LoginSession, "Login & Session", Terminal_16),
    (UsersGroups, "Users & Groups", Users_16),
    (OnlineAccounts, "Online Accounts", Security_16),
    (AboutComputer, "This Computer", Processor_16),
    (AboutOs, "About SunlightOS", System_18),
];

#[derive(Clone, Copy)]
struct Hit {
    page: Page,
    label: &'static str,
    top: u32,
}
const MIXER_TOP: u32 = 246;
const SETTINGS: &[(Page, &str, &str, u32)] = &[
    (
        Wallpaper,
        "Wallpaper gallery",
        "desktop background personal pictures refresh",
        200,
    ),
    (
        Wallpaper,
        "Bing Image of the Day",
        "download daily background",
        BING,
    ),
    (
        Wallpaper,
        "Wallpaper fit",
        "fill cover contain stretch",
        130,
    ),
    (Notifications, "Do Not Disturb", "dnd silence alerts", 85),
    (Mouse, "Pointer speed", "mouse sensitivity", 92),
    (
        Keyboard,
        "Keyboard model",
        "input language layout repeat shortcut ANSI ISO JIS",
        120,
    ),
    (
        Keyboard,
        "Input languages",
        "keyboard layout Persian English German French",
        150,
    ),
    (Mouse, "Pointer acceleration", "cursor", 132),
    (
        Monitor,
        "Resolution",
        "monitor screen size display mode",
        145,
    ),
    (Sound, "Application mixer", "audio streams gain mute میکسر صدا", MIXER_TOP),
    (Sound, "Volume", "audio output speakers mute", 198),
    (Sound, "System sounds", "play alerts", 276),
    (Sound, "Event volume", "system sounds", 308),
    (
        Sound,
        "Preview",
        "notification success warning error critical",
        355,
    ),
    (Sound, "Test Sound", "output speakers", 446),
    (Sound, "Monitor input", "microphone recording", 540),
    (Sound, "Mute input", "microphone", 541),
    (Sound, "Input gain", "line in microphone source", 572),
    (Network, "Ethernet", "adapter link state refresh", 90),
    (Network, "IPv4 address", "subnet mask prefix", 210),
    (Network, "Default gateway", "router", 270),
    (Network, "DNS server", "nameserver", 306),
    (Network, "Loopback", "local traffic", 390),
    (
        PowerThermal,
        "Power modes",
        "battery balanced performance",
        146,
    ),
    (
        PowerThermal,
        "Thermal & Cooling",
        "fan temperature sensors firmware auto",
        340,
    ),
    (PowerThermal, "Restore Safe Defaults", "reset", 483),
    (DateTime, "Time zone", "city map timezone location", 277),
    (DateTime, "Sync now", "ntp time synchronization", 210),
    (
        DateTime,
        "Clock format",
        "12-hour 24-hour 12 hour 24 hour am pm",
        12,
    ),
    (
        LoginSession,
        "Startup Apps",
        "optional applications add remove toggle order up down",
        240,
    ),
    (
        LoginSession,
        "Required Session Components",
        "login services",
        95,
    ),
    (UsersGroups, "Display name", "profile save name", 205),
    (UsersGroups, "Change Password", "credentials", 265),
    (
        UsersGroups,
        "Create Group",
        "members delete add remove",
        340,
    ),
    (
        OnlineAccounts,
        "Add Account",
        "microsoft authenticate sign in",
        120,
    ),
    (OnlineAccounts, "Disconnect", "remove account", 260),
    (AboutComputer, "Processor", "cpu cores architecture", 138),
    (AboutComputer, "Memory", "ram zram swap", 265),
    (AboutComputer, "Graphics", "backend resolution", 389),
    (AboutComputer, "Copy Report", "hardware uptime", 500),
    (
        AboutOs,
        "Operating System",
        "build version edition release kernel channel",
        124,
    ),
    (AboutOs, "Desktop and Core Components", "copy summary", 324),
];

fn title(page: Page) -> &'static str {
    PAGES.iter().find(|entry| entry.0 == page).unwrap().1
}
fn matches(query: &str) -> Vec<Hit> {
    let query = query.trim().to_ascii_lowercase();
    let mut hits = Vec::new();
    for (page, label, aliases, top) in PAGES
        .iter()
        .map(|&(page, name, _)| (page, name, "", 0))
        .chain(SETTINGS.iter().copied())
    {
        let name = label.to_ascii_lowercase();
        let rank = if name == query {
            0
        } else if name.starts_with(&query) {
            1
        } else if name.contains(&query) {
            2
        } else if !query.is_empty()
            && query.split_whitespace().all(|part| {
                aliases.contains(part)
                    || name.contains(part)
                    || title(page).to_ascii_lowercase().contains(part)
            })
        {
            3
        } else {
            continue;
        };
        hits.push((rank, Hit { page, label, top }));
    }
    hits.sort_by_key(|entry| entry.0);
    hits.into_iter().map(|entry| entry.1).collect()
}

#[derive(Default)]
pub struct Navigation {
    input_fonts: sun_font::advanced::InputFonts,
    active: bool,
    query: String,
    hits: Vec<Hit>,
    cursor: usize,
    pub scroll: u32,
    pub height: u32,
    pub focus: u32,
    pub buffer: Vec<u32>,
}
fn row(index: usize, height: u32) -> Rect {
    let step = (height.saturating_sub(58) / PAGES.len() as u32).clamp(22, 42);
    Rect::new(9, 54 + (index as u32 * step) as i32, RAIL - 18, step - 2)
}
fn text(canvas: &mut Canvas, rect: Rect, label: &str, ink: Color, role: FontRole) {
    if rect.x < 0 || rect.y < 0 || rect.x >= canvas.width as i32 || rect.y >= canvas.height as i32 {
        return;
    }
    sun_font::draw_text_vcenter(
        &mut canvas.sub_canvas(rect),
        label,
        0,
        0,
        rect.h,
        &TextStyle::new(role, ink),
    );
}
pub const BING: u32 = 422;
impl ControlPanelApp {
    pub fn chrome(&self, canvas: &mut Canvas, theme: &Theme) {
        let nav = &self.nav;
        canvas.fill_rect(Rect::new(0, 0, RAIL, canvas.height), theme.panel);
        canvas.vline(RAIL as i32 - 1, 0, canvas.height, theme.border);
        let field = Rect::new(9, 10, RAIL - 18, 34);
        canvas.fill_rounded_rect(field, 8, theme.bg);
        canvas.stroke_rounded_rect(
            field,
            8,
            1,
            if nav.active {
                theme.accent
            } else {
                theme.border
            },
        );
        Search_18.draw(
            canvas,
            Provider::Tabler,
            Rect::new(18, 18, 18, 18),
            theme.text_dim,
        );
        let hint = if nav.active {
            "Type to search…"
        } else {
            "Search    Ctrl+F"
        };
        let search_rect = Rect::new(44, 10, 150, 34);
        if nav.query.is_ascii() {
            text(
                canvas,
                search_rect,
                if nav.query.is_empty() {
                    hint
                } else {
                    &nav.query
                },
                theme.text,
                FontRole::UiRegular,
            );
        } else {
            use sunlight_ui::VecText;
            nav.input_fonts.sized(15).draw_vcenter(
                &mut canvas.sub_canvas(search_rect),
                &nav.query,
                0,
                0,
                search_rect.h,
                theme.text,
            );
        }
        for (index, &(page, label, icon)) in PAGES.iter().enumerate() {
            let rect = row(index, canvas.height);
            let ink = if page == self.page {
                canvas.fill_rounded_rect(rect, 8, theme.accent);
                theme.text_on_accent
            } else {
                theme.text
            };
            let size = if [Overview_18, Settings_18, System_18].contains(&icon) {
                18
            } else {
                16
            };
            icon.draw(
                canvas,
                Provider::Tabler,
                Rect::new(20, rect.y + (rect.h - size) as i32 / 2, size, size),
                ink,
            );
            text(
                canvas,
                Rect::new(48, rect.y, 150, rect.h),
                label,
                ink,
                FontRole::UiRegular,
            );
        }
        if !nav.active {
            return;
        }
        let left = RAIL as i32 + 20;
        let width = canvas.width.saturating_sub(RAIL + 40);
        canvas.fill_rect(
            Rect::new(RAIL as i32, 0, canvas.width, canvas.height),
            theme.bg,
        );
        text(
            canvas,
            Rect::new(left, 10, width, 42),
            if nav.hits.is_empty() {
                "No matching settings"
            } else {
                "Search settings"
            },
            theme.text,
            FontRole::UiTitle,
        );
        if nav.hits.is_empty() {
            text(
                canvas,
                Rect::new(left, 58, width, 30),
                "Try a different name or press Esc to return.",
                theme.text_dim,
                FontRole::UiRegular,
            );
        }
        for (index, hit) in nav
            .hits
            .iter()
            .enumerate()
            .skip(nav.first())
            .take(nav.visible())
        {
            let rect = Rect::new(left, 60 + ((index - nav.first()) * 56) as i32, width, 51);
            canvas.fill_rounded_rect(rect, 8, theme.panel);
            if index == nav.cursor {
                canvas.stroke_rounded_rect(rect, 8, 2, theme.accent);
            }
            text(
                canvas,
                Rect::new(left + 14, rect.y + 4, width, 22),
                hit.label,
                theme.text,
                FontRole::UiMedium,
            );
            text(
                canvas,
                Rect::new(left + 14, rect.y + 25, width, 22),
                title(hit.page),
                theme.text_dim,
                FontRole::UiRegular,
            );
        }
    }
    fn navigate(&mut self, page: Page, top: u32) {
        if self.page == Keyboard && page != Keyboard {
            self.keyboard.deactivate();
        }
        self.accounts.clear_secrets();
        self.date_time.deactivate();
        self.network = NetworkPageState::new();
        self.sound = SoundPageState::new();
        if page == Sound && top == MIXER_TOP {
            self.sound.show_mixer();
        }
        self.power_thermal = PowerThermalPageState::new();
        self.about = AboutPageState::new();
        self.page = page;
        self.nav.dismiss();
        self.nav.focus = top;
        if page == Wallpaper {
            self.refresh_wallpaper_list();
        }
        self.status_len = 0;
        self.set_client_bounds(self.win_w(), self.content_height());
        let target = if self.bing_focused() {
            self.bing_y() as u32 + 30
        } else {
            top
        };
        self.nav.scroll = target
            .saturating_sub(self.nav.height / 2)
            .min(self.win_h().saturating_sub(self.nav.height));
        match page {
            Wallpaper => {}
            AboutComputer | AboutOs => self.refresh_sysinfo(),
            LoginSession => {
                self.login_session.activate();
            }
            _ => {
                self.on_ready();
            }
        }
    }
    pub fn content_height(&self) -> u32 {
        self.nav.height.max(match self.page {
            Wallpaper => self.bing_rect().bottom() as u32 + 86,
            Sound => 792,
            PowerThermal | LoginSession => 705,
            Grid => 660,
            DateTime => 570,
            _ => 560,
        })
    }
}
impl Navigation {
    fn visible(&self) -> usize {
        (self.height.saturating_sub(60) / 56).max(1) as usize
    }
    fn first(&self) -> usize {
        (self.cursor + 1).saturating_sub(self.visible())
    }
    fn dismiss(&mut self) {
        self.active = false;
        self.query.clear();
        self.hits.clear();
        self.cursor = 0;
    }
    fn refresh(&mut self) {
        self.hits = matches(&self.query);
        self.cursor = 0;
    }
}
impl ControlPanelApp {
    pub fn route(&mut self, mut event: Event) -> Result<Event, bool> {
        let nav = &mut self.nav;
        if matches!(
            event,
            Event::KeyPress {
                keycode: 0x21,
                ctrl: true,
                pressed: true,
                ..
            }
        ) {
            nav.active = true;
            nav.refresh();
            return Err(true);
        }
        if let Event::Click { x, y } = event {
            if x < RAIL as i32 {
                if y < 50 {
                    nav.active = true;
                    nav.refresh();
                    return Err(true);
                }
                if let Some((_, &(page, _, _))) = PAGES
                    .iter()
                    .enumerate()
                    .find(|(index, _)| row(*index, nav.height).contains(Point::new(x, y)))
                {
                    self.navigate(page, 0);
                    return Err(true);
                }
                return Err(false);
            }
        }
        if nav.active {
            let mut open = None;
            match event {
                Event::Key('\n' | '\r') => open = Some(nav.cursor),
                Event::Key('\u{8}') => {
                    nav.query.pop();
                    nav.refresh();
                }
                Event::Key(ch) if !ch.is_control() && nav.query.len() < 64 => {
                    nav.query.push(ch);
                    nav.refresh();
                }
                Event::KeyPress {
                    keycode,
                    pressed: true,
                    ..
                } => match keycode {
                    KEY_ESC => nav.dismiss(),
                    0x0e => {
                        nav.query.pop();
                        nav.refresh();
                    }
                    0x48 => nav.cursor = nav.cursor.saturating_sub(1),
                    0x50 | 0x0f => {
                        nav.cursor = (nav.cursor + 1).min(nav.hits.len().saturating_sub(1))
                    }
                    KEY_ENTER => open = Some(nav.cursor),
                    _ => return Err(false),
                },
                Event::Click { y, .. } if y >= 60 => {
                    open = Some(nav.first() + (y as usize - 60) / 56)
                }
                Event::MouseWheel { delta, .. } => {
                    nav.cursor = nav
                        .cursor
                        .saturating_add_signed(delta.signum() as isize)
                        .min(nav.hits.len().saturating_sub(1))
                }
                Event::FocusChanged { focused: false } => {
                    nav.dismiss();
                    return Ok(event);
                }
                Event::Tick => return Ok(event),
                _ => return Err(false),
            }
            if let Some(hit) = open.and_then(|idx| nav.hits.get(idx)).copied() {
                self.navigate(hit.page, hit.top);
            }
            return Err(true);
        }
        let maximum = self.client_bounds.h.saturating_sub(nav.height);
        if maximum > 0 {
            let shift = match event {
                Event::MouseWheel { delta, .. } => delta.signum() as i32 * 54,
                Event::KeyPress {
                    keycode: 0x49,
                    pressed: true,
                    ..
                } => -240,
                Event::KeyPress {
                    keycode: 0x51,
                    pressed: true,
                    ..
                } => 240,
                _ => 0,
            };
            if shift != 0 {
                nav.scroll = nav.scroll.saturating_add_signed(shift).min(maximum);
                return Err(true);
            }
        }
        match &mut event {
            Event::MouseDown { x, y, .. }
            | Event::MouseUp { x, y, .. }
            | Event::Click { x, y }
            | Event::MouseMove { x, y }
            | Event::MouseWheel { x, y, .. } => {
                *x -= RAIL as i32;
                *y += nav.scroll as i32;
                if *x < 0 && !matches!(event, Event::MouseUp { .. } | Event::MouseMove { .. }) {
                    return Err(false);
                }
            }
            _ => {}
        }
        if matches!(event, Event::Click { .. } | Event::MouseDown { .. }) {
            nav.focus = 0;
        }
        Ok(event)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn destinations() {
        assert!(matches("24-hour")[0].page == DateTime);
        assert_eq!(matches("24-hour")[0].label, "Clock format");
        assert_eq!(matches("volume")[0].label, "Volume");
        assert_eq!(matches("mixer")[0].top, MIXER_TOP);
        assert_eq!(matches("میکسر")[0].top, MIXER_TOP);
        assert!(matches("impossible-query").is_empty());
        for &(page, name, _) in PAGES {
            assert!(matches(name)[0].page == page);
        }
    }
}
pub fn card(canvas: &mut Canvas, theme: &Theme, rect: Rect) {
    canvas.fill_rounded_rect(rect, 10, theme.panel);
    canvas.stroke_rounded_rect(rect, 10, 1, theme.chrome.subtle_border);
}
