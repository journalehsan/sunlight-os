use super::*;
use sunlight_icons::{Provider, Symbol};
use sunlight_ui::{
    horizon::{
        self, HorizonControl, HorizonControlState, HorizonLayout, HorizonMetrics, HorizonPalette,
    },
    image::IconImage,
    DesktopShortcut, WindowAction,
};

const MAX_TABS: usize = 8;
const NEW_TAB_WIDTH: u32 = 28;

#[derive(Default)]
pub(super) struct History {
    pub(super) back: Vec<String>,
    pub(super) forward: Vec<String>,
}

impl History {
    pub(super) fn visit(&mut self, url: &str) {
        if !url.is_empty() {
            if self.back.len() == 64 {
                self.back.remove(0);
            }
            self.back.push(url.into());
        }
        self.forward.clear();
    }
}

impl RabbitApp {
    fn traverse(&mut self, forward: bool) {
        if self.fetch_slots.is_none() && (self.pending_fetch || self.navigation_draining) {
            return;
        }
        let history = &mut self.history;
        let (from, to) = if forward {
            (&mut history.forward, &mut history.back)
        } else {
            (&mut history.back, &mut history.forward)
        };
        if let Some(url) = from.pop() {
            to.push(self.navigation_url.clone());
            self.url_input.set_text(&url);
            self.open_address(false);
        }
    }
}

pub(super) fn controls(root: Rect) -> HorizonLayout {
    horizon::layout_controls(
        root.x,
        root.y,
        root.w,
        TAB_H,
        HorizonMetrics {
            button_size: 24,
            button_spacing: 3,
            ..Default::default()
        },
        false,
        false,
    )
}

pub(super) fn icon(canvas: &mut Canvas, rect: Rect, symbol: Symbol, size: u32, color: Color) {
    if rect.w >= size && rect.h >= size {
        let left = rect.x + ((rect.w - size) / 2) as i32;
        let top = rect.y + ((rect.h - size) / 2) as i32;
        symbol.draw(
            canvas,
            Provider::Tabler,
            Rect::new(left, top, size, size),
            color,
        );
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Target {
    Back,
    Forward,
    Reload,
    Tab(usize),
    CloseTab(usize),
    NewTab,
    Window(WindowAction),
}

struct Strip {
    first: usize,
    count: usize,
    width: u32,
    bounds: Rect,
}

impl Strip {
    fn new(bounds: Rect, count: usize, active: usize) -> Self {
        let available = bounds.w.saturating_sub(NEW_TAB_WIDTH + 24);
        let visible = count.min((available / 78).max(1) as usize);
        let first = (active + 1).saturating_sub(visible);
        Self {
            first,
            count: visible,
            width: (available / visible as u32).min(200),
            bounds,
        }
    }

    fn tabs(&self) -> impl Iterator<Item = (usize, Rect, Rect)> + '_ {
        (0..self.count).map(move |index| {
            let rect = Rect::new(
                self.bounds.x + (self.width * index as u32) as i32,
                self.bounds.y,
                self.width,
                self.bounds.h,
            );
            let close = Rect::new(rect.right() - 24, rect.y + 4, 20, 20);
            (self.first + index, rect, close)
        })
    }

    fn add(&self) -> Rect {
        Rect::new(
            self.bounds.x + (self.count as u32 * self.width) as i32,
            self.bounds.y,
            NEW_TAB_WIDTH.min(self.bounds.w),
            self.bounds.h,
        )
    }
}

pub(super) struct Browser {
    tabs: Vec<RabbitApp>,
    active: usize,
    pressed: Option<Target>,
    action: Option<WindowAction>,
    logo: Option<IconImage>,
}

impl Browser {
    pub(super) fn new(app: RabbitApp) -> Self {
        Self {
            tabs: vec![app],
            active: 0,
            pressed: None,
            action: None,
            logo: IconImage::parse(include_bytes!(
                "../../docs/icons/SunlightOS/apps/48/internet-web-browser.svg"
            ))
            .ok(),
        }
    }

    fn strip(&self) -> Strip {
        Strip::new(
            self.tabs[self.active].layout.tab,
            self.tabs.len(),
            self.active,
        )
    }

    fn hit(&self, point: Point) -> Option<Target> {
        let layout = self.tabs[self.active].layout;
        let controls = controls(layout.root);
        for (rect, action) in [
            (controls.minimize, WindowAction::Minimize),
            (controls.maximize, WindowAction::MaximizeToggle),
            (controls.close, WindowAction::Close),
        ] {
            if rect.contains(point) {
                return Some(Target::Window(action));
            }
        }
        for (rect, target) in [
            (layout.back, Target::Back),
            (layout.forward, Target::Forward),
            (layout.reload, Target::Reload),
        ] {
            if rect.contains(point) {
                return Some(target);
            }
        }
        if !layout.tab.contains(point) {
            return None;
        }
        let strip = self.strip();
        for (index, tab, close) in strip.tabs() {
            if tab.contains(point) {
                return Some(if close.contains(point) {
                    Target::CloseTab(index)
                } else {
                    Target::Tab(index)
                });
            }
        }
        Some(if strip.add().contains(point) {
            Target::NewTab
        } else {
            Target::Window(WindowAction::Drag)
        })
    }

    fn select(&mut self, index: usize) {
        let bounds = self.tabs[self.active].client_bounds;
        self.tabs[self.active].update(Event::FocusChanged { focused: false });
        self.active = index;
        let current = &mut self.tabs[index];
        current.set_client_bounds(bounds.w, bounds.h);
        current.update(Event::FocusChanged { focused: true });
    }

    fn activate(&mut self, target: Target) {
        let count = self.tabs.len();
        self.pressed = None;
        let current = &mut self.tabs[self.active];
        match target {
            Target::Back => current.traverse(false),
            Target::Forward => current.traverse(true),
            Target::Reload if current.pending_fetch => current.stop_navigation(),
            Target::Reload => current.reload(),
            Target::Window(action) => self.action = Some(action),
            Target::Tab(index) => self.select(index),
            Target::NewTab if count < MAX_TABS => {
                let mut next = RabbitApp::new(Some("rappid:startpage"));
                next.runtime = current.runtime.clone();
                next.fetch_slots = current.fetch_slots.clone();
                next.image_runtime = current.image_runtime.clone();
                next.image_lane = current.image_lane.clone();
                next.shield = current.shield.clone();
                next.url_input.active = true;
                next.url_input
                    .update(Event::key_press(0x1e, true, false, true, false, false));
                self.tabs.push(next);
                self.select(self.tabs.len() - 1);
            }
            Target::NewTab => {}
            Target::CloseTab(_) if self.tabs.len() == 1 => self.action = Some(WindowAction::Close),
            Target::CloseTab(index) => {
                if index == self.active {
                    self.select(if index == 0 { 1 } else { index - 1 });
                }
                self.tabs
                    .remove(index)
                    .shield_stats
                    .cancelled
                    .store(true, core::sync::atomic::Ordering::Release);
                if index < self.active {
                    self.active -= 1;
                }
            }
        }
    }

    fn draw_header(&self, canvas: &mut Canvas, theme: &Theme) {
        let current = &self.tabs[self.active];
        let layout = current.layout;
        let hovered = current.pointer.and_then(|point| self.hit(point));
        canvas.fill_rect(Rect::new(0, 0, layout.root.w, TAB_H), theme.bg);
        if let Some(logo) = &self.logo {
            canvas.draw_icon(logo, Rect::new(7, 6, 20, 20));
        }
        let busy =
            current.fetch_slots.is_none() && (current.pending_fetch || current.navigation_draining);
        for (target, rect, glyph, enabled) in [
            (
                Target::Back,
                layout.back,
                Symbol::Back,
                !busy && !current.history.back.is_empty(),
            ),
            (
                Target::Forward,
                layout.forward,
                Symbol::Forward,
                !busy && !current.history.forward.is_empty(),
            ),
            (
                Target::Reload,
                layout.reload,
                if current.pending_fetch {
                    Symbol::Stop
                } else {
                    Symbol::Refresh
                },
                !current.navigation_draining,
            ),
        ] {
            if enabled && hovered == Some(target) {
                canvas.fill_rounded_rect(rect, 5, theme.chrome.control_hover);
            }
            icon(
                canvas,
                rect,
                glyph,
                18,
                if enabled {
                    theme.icon_foreground
                } else {
                    theme.icon_disabled
                },
            );
        }

        let strip = self.strip();
        for (index, rect, close) in strip.tabs() {
            let active = index == self.active;
            let tab = &self.tabs[index];
            let label = if tab.pending_fetch {
                "Loading…"
            } else {
                &tab.tab_title
            };
            if active {
                canvas.fill_rounded_rect(rect, 6, theme.panel_alt);
                canvas.fill_rect(
                    Rect::new(rect.x, rect.bottom() - 6, rect.w, 6),
                    theme.panel_alt,
                );
                canvas.hbar(
                    rect.x + 5,
                    rect.y,
                    rect.w.saturating_sub(10),
                    2,
                    theme.accent,
                );
            } else if hovered == Some(Target::Tab(index)) {
                canvas.fill_rounded_rect(rect, 6, theme.chrome.control_hover);
            } else {
                canvas.vline(rect.right() - 1, rect.y + 7, 15, theme.border);
            }
            if rect.w >= 36 {
                let title = browser_ui::fit_text(label, rect.w - 36, &F_SMALL);
                F_SMALL.draw_vcenter(
                    canvas,
                    &title,
                    rect.x + 9,
                    rect.y,
                    rect.h,
                    if active { theme.text } else { theme.text_muted },
                );
            }
            if rect.w >= 24 {
                if hovered == Some(Target::CloseTab(index)) {
                    canvas.fill_rounded_rect(close, 5, theme.chrome.control_hover);
                }
                icon(canvas, close, Symbol::Close, 16, theme.icon_muted);
            }
        }
        let add = strip.add();
        if hovered == Some(Target::NewTab) {
            canvas.fill_rounded_rect(add, 5, theme.chrome.control_hover);
        }
        F_UI.draw_vcenter(
            canvas,
            "+",
            add.x + (add.w as i32 - F_UI.measure_w("+") as i32) / 2,
            add.y,
            add.h,
            if self.tabs.len() < MAX_TABS {
                theme.text
            } else {
                theme.icon_disabled
            },
        );

        let controls = controls(layout.root);
        let palette = HorizonPalette::from_theme(theme);
        for (rect, kind, action) in [
            (
                controls.minimize,
                HorizonControl::Minimize,
                WindowAction::Minimize,
            ),
            (
                controls.maximize,
                HorizonControl::Maximize,
                WindowAction::MaximizeToggle,
            ),
            (controls.close, HorizonControl::Close, WindowAction::Close),
        ] {
            let target = Some(Target::Window(action));
            let state = if hovered != target {
                HorizonControlState::Rest
            } else if self.pressed == target {
                HorizonControlState::Pressed
            } else {
                HorizonControlState::Hover
            };
            horizon::draw_control(canvas, rect, kind, state, true, false, &palette, 5);
        }
    }
}

impl App for Browser {
    fn view(&mut self, canvas: &mut Canvas, theme: &Theme) {
        self.tabs[self.active].view(canvas, theme);
        self.draw_header(canvas, theme);
    }

    fn take_window_action(&mut self) -> Option<WindowAction> {
        self.action.take()
    }

    fn desktop_shortcut(&mut self, shortcut: DesktopShortcut) -> Option<bool> {
        let count = self.tabs.len();
        let target = match shortcut {
            DesktopShortcut::NewTab => Target::NewTab,
            DesktopShortcut::CloseTab => Target::CloseTab(self.active),
            DesktopShortcut::NextTab => Target::Tab((self.active + 1) % count),
            DesktopShortcut::PreviousTab => Target::Tab((self.active + count - 1) % count),
            DesktopShortcut::Quit => Target::Window(WindowAction::Close),
            _ => return None,
        };
        self.activate(target);
        Some(true)
    }

    fn window_event(&mut self, event: WindowEvent) -> bool {
        self.pressed = None;
        self.tabs[self.active].window_event(event)
    }

    fn update(&mut self, event: Event) -> bool {
        if let Some(changed) =
            DesktopShortcut::from_event(event).and_then(|key| self.desktop_shortcut(key))
        {
            return changed;
        }
        match event {
            Event::MouseWheel { x, y, delta }
                if delta != 0 && self.tabs[self.active].layout.tab.contains(Point::new(x, y)) =>
            {
                let count = self.tabs.len();
                self.select((self.active + if delta < 0 { 1 } else { count - 1 }) % count);
                return true;
            }
            Event::MouseDown { x, y, button: 0 } => {
                let point = Point::new(x, y);
                self.pressed = self.hit(point);
                if let Some(target) = self.pressed {
                    self.tabs[self.active].pointer = Some(point);
                    if target == Target::Window(WindowAction::Drag) {
                        self.action = Some(WindowAction::Drag);
                        return false;
                    }
                    return true;
                }
            }
            Event::Click { x, y } => {
                let hit = self.hit(Point::new(x, y));
                if let Some(pressed) = self.pressed.take() {
                    if Some(pressed) == hit && pressed != Target::Window(WindowAction::Drag) {
                        self.activate(pressed);
                    }
                    return true;
                }
                if hit.is_some() {
                    return false;
                }
            }
            Event::PointerOwnership {
                owned: false,
                captured: false,
            }
            | Event::FocusChanged { focused: false } => self.pressed = None,
            _ => {}
        }
        let (changed, menu_command, policy) = {
            let tab = &mut self.tabs[self.active];
            let revision = tab.shield.revision;
            let changed = tab.update(event);
            let menu_command = tab.menu_command.take();
            let policy = (tab.shield.revision != revision).then(|| tab.shield.clone());
            (changed, menu_command, policy)
        };
        if let Some(command) = menu_command {
            match command {
                0 => self.activate(Target::NewTab),
                1 => self.action = Some(WindowAction::Close),
                _ => {}
            }
            return true;
        }
        if let Some(policy) = policy {
            for (index, other) in self.tabs.iter_mut().enumerate() {
                if index != self.active {
                    other.shield.settings = policy.settings.clone();
                    other.shield_changed();
                }
            }
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn click(browser: &mut Browser, rect: Rect) {
        let left = rect.x + 2;
        let top = rect.y + 2;
        browser.update(Event::mouse_down(left, top, 0));
        browser.update(Event::click(left, top));
    }

    #[test]
    fn switching_or_closing_another_tab_retains_address_and_history() {
        let mut tab = RabbitApp::new(None);
        tab.url_input.set_text("https://distrowatch.com/");
        tab.history.visit("rappid:startpage");
        let mut browser = Browser::new(tab);
        let add = browser.strip().add();
        click(&mut browser, add);
        assert_eq!(browser.active, 1);
        let first = browser.strip().tabs().next().unwrap().1;
        click(&mut browser, first);
        assert_eq!(browser.active, 0);
        assert_eq!(
            browser.tabs[0].url_input.value(),
            "https://distrowatch.com/"
        );
        let close = browser.strip().tabs().nth(1).unwrap().2;
        click(&mut browser, close);
        assert_eq!(browser.tabs.len(), 1);
        assert_eq!(browser.tabs[0].history.back, ["rappid:startpage"]);
        assert_eq!(browser.take_window_action(), None);
    }

    #[test]
    fn drag_is_press_only_and_cannot_release_onto_close() {
        let mut browser = Browser::new(RabbitApp::new(None));
        for width in [240, 420, 800, 1080] {
            browser.window_event(WindowEvent::Resized { width, height: 480 });
            let root = browser.tabs[0].layout.root;
            let buttons = controls(root);
            let start = browser.strip().add().right() + 2;
            assert!(start < buttons.minimize.x);
            browser.update(Event::mouse_down(start, 12, 0));
            assert_eq!(browser.take_window_action(), Some(WindowAction::Drag));
            browser.update(Event::click(buttons.close.x + 2, 12));
            assert_eq!(browser.take_window_action(), None);
            click(&mut browser, buttons.maximize);
            assert_eq!(
                browser.take_window_action(),
                Some(WindowAction::MaximizeToggle)
            );
        }
    }

    #[test]
    fn application_menu_close_command_requests_window_close() {
        let mut browser = Browser::new(RabbitApp::new(None));
        let menu = browser.tabs[0].menu_button_rect();
        browser.update(Event::mouse_down(menu.x + 2, menu.y + 2, 0));
        browser.tabs[0].menu_focus = 8;
        browser.update(Event::key_press(0x1c, true, false, false, false, false));
        assert_eq!(browser.take_window_action(), Some(WindowAction::Close));
    }
}
