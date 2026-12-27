use crate::conversation;
use sun_font::{Typography, VecFont};
use sunlight_icons::{Provider, Symbol};
#[cfg(feature = "conversation-v1-test")]
use sunlight_ipc::debug_log;
use sunlight_ui::{
    horizon::{
        self, HorizonControl as Control, HorizonControlState as State, HorizonMetrics,
        HorizonPalette,
    },
    Canvas, Event, Point, Rect, Theme, VecText, WindowAction,
};
pub static FONT_UI_SMALL: VecFont = Typography::UI_SMALL;
#[cfg(target_os = "linux")]
pub static FONT_UI_MEDIUM: crate::host_font::BodyFont = crate::host_font::BodyFont;
#[cfg(not(target_os = "linux"))]
pub static FONT_UI_MEDIUM: VecFont = Typography::UI_MEDIUM;
pub static FONT_UI_TITLE: VecFont = Typography::UI_TITLE;

pub fn logo(c: &mut Canvas, x: i32, y: i32, large: bool) {
    let size = if large { 48 } else { 24 };
    sunlight_icons::ColorIcon::lookup("Applications", "wiseowl")
        .expect("Wise Owl consumer pack")
        .draw(c, Rect::new(x, y, size, size));
}

const NAV: [(&str, Symbol, u32); 6] = [
    ("New Chat", Symbol::NewFile, 18),
    ("Conversations", Symbol::Overview, 18),
    ("Activity", Symbol::Performance, 18),
    ("Health", Symbol::Processor, 16),
    ("Privacy", Symbol::Security, 16),
    ("Settings", Symbol::Settings, 18),
];
pub struct UiState {
    pub width: u32,
    pub height: u32,
    pub conversation_page: conversation::ConversationPage,
    pub action: Option<WindowAction>,
    page: usize,
    collapsed: bool,
    focused: bool,
    hover: Option<usize>,
    pressed: Option<usize>,
    light: Option<bool>,
}
impl UiState {
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            conversation_page: conversation::ConversationPage::new(),
            action: None,
            page: 1,
            collapsed: false,
            focused: true,
            hover: None,
            pressed: None,
            light: None,
        }
    }
    fn nav(&self) -> u32 {
        if self.collapsed || self.width < 740 {
            54
        } else {
            198
        }
    }
    fn controls(&self) -> [(Rect, Control, WindowAction); 3] {
        let l = horizon::layout_controls(
            0,
            0,
            self.width,
            38,
            HorizonMetrics {
                button_size: 24,
                button_spacing: 5,
                ..Default::default()
            },
            false,
            false,
        );
        [
            (l.minimize, Control::Minimize, WindowAction::Minimize),
            (l.maximize, Control::Maximize, WindowAction::MaximizeToggle),
            (l.close, Control::Close, WindowAction::Close),
        ]
    }
    fn row(&self, i: usize) -> Rect {
        Rect::new(8, 98 + i as i32 * 41, self.nav() - 16, 36)
    }
    fn hit(&self, p: Point) -> Option<usize> {
        if p.y < 38 {
            return self
                .controls()
                .iter()
                .position(|v| v.0.contains(p))
                .map(|i| i + 7)
                .or(Some(10));
        }
        if Rect::new(8, 48, self.nav() - 16, 38).contains(p) {
            return Some(6);
        }
        (0..6).find(|i| self.row(*i).contains(p))
    }
    pub fn draw(&mut self, c: &mut Canvas, theme: &Theme) {
        let t = &match self.light {
            Some(true) => Theme::sunlight_light(),
            Some(false) => Theme::sunlight_dark(),
            None => theme.clone(),
        };
        let n = self.nav();
        c.fill_rect(Rect::new(0, 0, self.width, self.height), t.bg);
        c.fill_rect(Rect::new(0, 38, n, self.height.saturating_sub(38)), t.panel);
        c.vline(n as i32, 38, self.height.saturating_sub(38), t.border);
        c.fill_rect(
            Rect::new(0, 0, self.width, 38),
            if self.focused {
                t.chrome.titlebar_active
            } else {
                t.chrome.titlebar_inactive
            },
        );
        logo(c, 12, 7, false);
        FONT_UI_MEDIUM.draw_vcenter(
            c,
            "Wise Owl",
            45,
            0,
            38,
            if self.focused { t.text } else { t.text_dim },
        );
        c.hline(0, 37, self.width, t.border);
        for (i, (r, k, _)) in self.controls().into_iter().enumerate() {
            let state = if self.hover != Some(i + 7) {
                State::Rest
            } else if self.pressed == self.hover {
                State::Pressed
            } else {
                State::Hover
            };
            horizon::draw_control(
                c,
                r,
                k,
                state,
                self.focused,
                false,
                &HorizonPalette::from_theme(t),
                5,
            );
        }
        Symbol::Menu.draw(c, Provider::Tabler, Rect::new(17, 57, 20, 20), t.text);
        if n > 60 {
            FONT_UI_SMALL.draw(c, "Workspace", 53, 58, t.text_dim);
        }
        for (i, (name, s, size)) in NAV.into_iter().enumerate() {
            let r = self.row(i);
            let active = self.page == i;
            if active || self.hover == Some(i) {
                c.fill_rounded_rect(
                    r,
                    8,
                    if active {
                        t.panel.mix(t.accent, 42)
                    } else {
                        t.chrome.control_hover
                    },
                );
            }
            if active {
                c.fill_rounded_rect(Rect::new(r.x, r.y + 7, 3, 22), 1, t.accent);
            }
            s.draw(
                c,
                Provider::Tabler,
                Rect::new(27 - size as i32 / 2, r.y + 18 - size as i32 / 2, size, size),
                if active || i == 0 {
                    t.accent
                } else {
                    t.icon_foreground
                },
            );
            if n > 60 {
                FONT_UI_MEDIUM.draw_vcenter(c, name, 52, r.y, 36, t.text);
            }
        }
        let area = Rect::new(
            n as i32 + 1,
            38,
            self.width.saturating_sub(n + 1),
            self.height.saturating_sub(38),
        )
        .inset(16);
        if area.w < 210 || area.h < 130 {
            return;
        }
        if self.page == 1 {
            self.conversation_page.draw(c, t, area);
            return;
        }
        FONT_UI_TITLE.draw(c, NAV[self.page].0, area.x, area.y, t.text);
        let y = area.y + 45;
        match self.page {
            2 => self.conversation_page.activity.draw(
                c,
                t,
                Rect::new(area.x, y, area.w, area.h - 45),
                true,
            ),
            3 => {
                FONT_UI_MEDIUM.draw(c, self.conversation_page.health(), area.x, y, t.text_dim);
            }
            4 => {
                for (i, line) in [
                    "Messages stay in this window until cleared or closed.",
                    "Questions go to the local Brain service.",
                    "External drafts are copy-only. Clipboard history may retain copies.",
                ]
                .iter()
                .enumerate()
                {
                    FONT_UI_SMALL.draw(c, line, area.x, y + i as i32 * 30, t.text_dim);
                }
            }
            _ => {
                FONT_UI_MEDIUM.draw(c, "Appearance", area.x, y, t.text);
                for (i, label) in ["System", "Light", "Dark"].iter().enumerate() {
                    let r = Rect::new(area.x + i as i32 * 82, y + 32, 78, 34);
                    c.fill_rounded_rect(
                        r,
                        7,
                        if self.light == [None, Some(true), Some(false)][i] {
                            t.panel.mix(t.accent, 60)
                        } else {
                            t.panel
                        },
                    );
                    FONT_UI_SMALL.draw_vcenter(c, label, r.x + 10, r.y, r.h, t.text);
                }
            }
        }
    }
    pub fn update(&mut self, e: Event) -> bool {
        if let Event::FocusChanged { focused } = e {
            self.focused = focused;
            self.pressed = None;
            self.hover = None;
            self.conversation_page.update(e);
            return true;
        }
        if matches!(e, Event::Tick) {
            return self.conversation_page.update(e);
        }
        let hit = e.pos().and_then(|p| self.hit(p));
        let mut dirty = false;
        match e {
            Event::MouseMove { .. } => {
                dirty = self.hover != hit;
                self.hover = hit;
            }
            Event::MouseDown { button: 0, .. } => {
                self.pressed = hit;
                if hit == Some(10) {
                    self.action = Some(WindowAction::Drag)
                }
                if hit.is_some() {
                    return true;
                }
            }
            Event::Click { x, y } => {
                let down = self.pressed.take();
                if let Some(i) = hit {
                    match i {
                        0 => {
                            self.conversation_page.new_chat();
                            self.page = 1
                        }
                        1..=5 => self.page = i,
                        6 => self.collapsed = !self.collapsed,
                        7..=9 if down == hit => self.action = Some(self.controls()[i - 7].2),
                        _ => {}
                    }
                    return true;
                }
                if self.page == 5 {
                    for (i, value) in [None, Some(true), Some(false)].into_iter().enumerate() {
                        if Rect::new(self.nav() as i32 + 17 + i as i32 * 82, 131, 78, 34)
                            .contains(Point::new(x, y))
                        {
                            self.light = value;
                            return true;
                        }
                    }
                }
            }
            Event::KeyPress {
                keycode: 0x02..=0x07,
                pressed: true,
                alt: true,
                ..
            } => {
                if let Event::KeyPress { keycode, .. } = e {
                    self.page = (keycode - 2) as usize;
                    if self.page == 0 {
                        self.conversation_page.new_chat();
                        self.page = 1
                    }
                }
                return true;
            }
            _ => {}
        }
        (self.page == 1 && self.conversation_page.update(e)) || dirty
    }
}
#[cfg(feature = "conversation-v1-test")]
pub fn run_conversation_v1_gate() {
    if !conversation::run_deterministic_gate() {
        debug_log("[WISEOWL-GUI-CHAT] GATE_FAILED\n");
        return;
    }

    for marker in [
        "[WISEOWL-GUI-CHAT] INPUT_FOCUS PASS\n",
        "[WISEOWL-GUI-CHAT] ENGLISH_INPUT PASS\n",
        "[WISEOWL-GUI-CHAT] PERSIAN_INPUT PASS\n",
        "[WISEOWL-GUI-CHAT] SUBMIT PASS\n",
        "[WISEOWL-GUI-CHAT] USER_MESSAGE PASS\n",
        "[WISEOWL-GUI-CHAT] ASSISTANT_MESSAGE PASS\n",
        "[WISEOWL-GUI-CHAT] CLARIFICATION PASS\n",
        "[WISEOWL-GUI-CHAT] CONFIRMATION PASS\n",
        "[WISEOWL-GUI-CHAT] CANCELLATION PASS\n",
        "[WISEOWL-GUI-CHAT] ACTION_PROGRESS PASS\n",
        "[WISEOWL-GUI-CHAT] OUTCOME_READY PASS\n",
        "[WISEOWL-GUI-CHAT] TIMEOUT PASS\n",
        "[WISEOWL-GUI-CHAT] OFFLINE PASS\n",
        "[WISEOWL-GUI-CHAT] BOUNDS PASS\n",
        "[WISEOWL-GUI-CHAT] SECURITY_BOUNDARY PASS\n",
        "[WISEOWL-GUI-CHAT] COMPLETE PASS\n",
    ] {
        debug_log(marker);
    }
}
