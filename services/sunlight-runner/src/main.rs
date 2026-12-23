#![no_std]
#![no_main]

extern crate alloc;

mod command;
mod completion;

use alloc::{format, string::String, vec, vec::Vec};
use sun_font::{draw_text_vcenter, FontRole, TextStyle, VecFont};
use sunlight_dialogs::{DialogClient, DialogRequest, DialogResult, OpenFileRequest};
use sunlight_ipc::{
    debug_log,
    launch_trace::{LaunchSource, LaunchTrace},
    monotonic_millis, ProcessExit, SgpMsg,
};
use sunlight_libc::{
    self as libc,
    sun_exec::{self, LaunchError},
};
use sunlight_ui::{
    request_close,
    widgets::{Button, ButtonState, Checkbox, TextInput},
    App, Canvas, DesktopShortcut, Event, Point, Rect, Theme, UiSymbol, Window, WindowConfig,
    WindowDecoration,
};

static BODY: VecFont = VecFont(FontRole::UiLarge);
static BUTTON: VecFont = VecFont(FontRole::UiMedium);
const WIDTH: u32 = 520;
const HEIGHT: u32 = 332;
const INPUT: Rect = Rect::new(76, 78, 320, 34);
const BROWSE: Rect = Rect::new(408, 78, 92, 34);
const RESULTS: Rect = Rect::new(76, 116, 424, 116);
const ADMIN: Rect = Rect::new(44, 240, 456, 26);
const STATUS: Rect = Rect::new(20, 268, 480, 22);
const CLEAR: Rect = Rect::new(20, 294, 102, 28);
const PALETTE: Rect = Rect::new(130, 294, 80, 28);
const CANCEL: Rect = Rect::new(328, 294, 80, 28);
const RUN: Rect = Rect::new(420, 294, 80, 28);

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    debug_log("[RUNNER] panic\n");
    ProcessExit::exit(1);
}

struct Runner {
    input: TextInput<'static, { command::MAX_INPUT }>,
    admin: Checkbox<'static>,
    status: Option<(&'static str, bool)>,
    icon: Option<sunlight_ui::image::RgbaImage>,
    light: bool,
    logical: Vec<u32>,
    pixel_width: u32,
    pixel_height: u32,
    worker: bool,
    loading_history: bool,
    history: Vec<String>,
    rows: Vec<completion::Suggestion>,
    selected: Option<usize>,
    serial: u32,
    pending: bool,
    edited_at: u64,
}

impl Runner {
    fn new(pixel_width: u32, pixel_height: u32) -> Self {
        let mut input = TextInput::new(INPUT)
            .with_placeholder("Application name or path")
            .with_clipboard_source(b"Run")
            .with_menu_bounds(Rect::new(0, 0, WIDTH, HEIGHT))
            .with_font(&BODY);
        input.active = true;
        Self {
            input,
            admin: Checkbox::new(ADMIN, "Request administrative privileges").with_font(&BUTTON),
            status: None,
            icon: None,
            light: libc::env::getenv(b"SUNLIGHT_THEME") == Some("light"),
            logical: if pixel_width == WIDTH && pixel_height == HEIGHT {
                Vec::new()
            } else {
                vec![0; (WIDTH * HEIGHT) as usize]
            },
            pixel_width,
            pixel_height,
            worker: false,
            loading_history: false,
            history: Vec::new(),
            rows: Vec::new(),
            selected: None,
            serial: 0,
            pending: false,
            edited_at: 0,
        }
    }

    fn dismiss(&mut self) -> bool {
        let was_open = self.pending || !self.rows.is_empty();
        self.pending = false;
        self.rows.clear();
        self.selected = None;
        was_open
    }

    fn query(&mut self, history: bool) {
        self.dismiss();
        if !self.worker {
            return;
        }
        let (prefix, _) = command::first(self.input.value());
        if prefix.is_empty() && !history {
            return;
        }
        self.serial = self.serial.wrapping_add(1);
        self.pending = true;
        self.edited_at = monotonic_millis();
        completion::submit(self.serial, prefix, self.history.clone());
    }

    fn receive(&mut self) -> bool {
        if self.loading_history {
            if let Some(history) = completion::take_history() {
                self.loading_history = false;
                self.history = history;
            }
        }
        if !self.pending {
            return false;
        }
        let Some(result) = completion::take() else {
            return false;
        };
        if self.serial != result.serial {
            return false;
        }
        self.pending = false;
        self.rows = result.rows;
        if !self.rows.is_empty() {
            debug_log(&format!(
                "[RUNNER] suggestions_ready elapsed_ms={} rows={}\n",
                monotonic_millis().saturating_sub(self.edited_at),
                self.rows.len()
            ));
        }
        true
    }

    fn choose(&mut self, index: usize, run: bool, request_admin: bool) -> bool {
        if let Some(row) = self.rows.get(index) {
            let directory = row.directory;
            let (_, suffix) = command::first(self.input.value());
            let Some(text) = command::replace_first(&row.value, suffix) else {
                return self.fail("The completed command is too long.");
            };
            self.input.set_text(&text);
            self.input.active = true;
            self.status = None;
            if directory {
                self.query(false);
                return true;
            }
            self.dismiss();
        }
        if run {
            self.launch(request_admin)
        } else {
            true
        }
    }

    fn navigate(&mut self, up: bool) -> bool {
        if self.rows.is_empty() {
            if !self.pending {
                self.query(true);
            }
        } else {
            let count = self.rows.len();
            self.selected = Some(match self.selected {
                None if up && !self.input.value().is_empty() => count - 1,
                None => 0,
                Some(index) if up && !self.input.value().is_empty() => (index + count - 1) % count,
                Some(index) => (index + 1) % count,
            });
        }
        true
    }

    fn first_visible_row(&self) -> usize {
        self.selected
            .unwrap_or(0)
            .saturating_add(1)
            .saturating_sub(completion::ROWS)
    }

    fn fail(&mut self, message: &'static str) -> bool {
        self.dismiss();
        self.status = Some((message, true));
        self.input.active = true;
        true
    }

    fn launch(&mut self, chord: bool) -> bool {
        if chord {
            self.admin.checked = true;
        }
        let words = match command::parse(self.input.value()) {
            Ok(words) if !words.is_empty() => words,
            Ok(_) => return self.fail("Enter an application name or path."),
            Err(command::ParseError::UnclosedQuote) => {
                return self.fail("Close the quotation mark and try again.")
            }
            Err(command::ParseError::TooManyWords) => {
                return self.fail("Run accepts at most seven arguments.")
            }
            Err(command::ParseError::WordTooLong) => {
                return self.fail("The application name, path or argument is too long.")
            }
        };
        let Some(executable) = command::expand_home(&words[0], libc::env::getenv(b"HOME")) else {
            return self.fail("The home directory is unavailable in this session.");
        };
        if self.admin.checked {
            if let Err(error) = sun_exec::inspect_command(executable.as_bytes()) {
                return self.fail(launch_error(error));
            }
            debug_log("[RUNNER] administrative_launch_unavailable\n");
            return self.fail("Administrative launch is unavailable from Desktop Run.");
        }
        let now = monotonic_millis();
        let trace = LaunchTrace::new(now.max(1), LaunchSource::Runner, now);
        let args: Vec<&[u8]> = words[1..]
            .iter()
            .map(|argument| argument.as_bytes())
            .collect();
        let mut request =
            sun_exec::LaunchRequest::new(trace, LaunchSource::Runner, executable.as_bytes());
        request.args = &args;
        match sun_exec::launch(request) {
            Ok(result) => {
                if let Some(history) = completion::take_history() {
                    self.history = history;
                }
                if let Some(entry) = sun_exec::application_registry()
                    .iter()
                    .find(|entry| entry.executable() == result.path())
                {
                    completion::remember(&mut self.history, entry.canonical_id());
                } else if matches!(
                    result.path(),
                    b"/bin/sshl" | b"/bin/sh" | b"/bin/ssh" | b"/usr/bin/ssh"
                ) {
                    if let Some(name) = result
                        .path()
                        .rsplit(|byte| *byte == b'/')
                        .next()
                        .and_then(|name| core::str::from_utf8(name).ok())
                    {
                        completion::remember(&mut self.history, name);
                    }
                }
                request_close();
                true
            }
            Err(error) => self.fail(launch_error(error)),
        }
    }

    fn browse(&mut self) -> bool {
        self.dismiss();
        let request = DialogRequest::OpenFile(OpenFileRequest {
            title: String::from("Choose an executable"),
            initial_dir: libc::env::getenv(b"HOME").map(String::from),
            allowed_mime_types: Vec::new(),
            allowed_extensions: Vec::new(),
            allow_multiple: false,
            show_preview: false,
            confirm_button_label: Some(String::from("Choose")),
        });
        match DialogClient::new().show_native(&request) {
            Ok(DialogResult::FileSelected(path)) => {
                let (_, suffix) = command::first(self.input.value());
                let Some(text) = command::replace_first(&path, suffix) else {
                    return self.fail("The selected path is too long.");
                };
                self.input.set_text(&text);
                self.status = None;
            }
            Ok(_) => {}
            Err(_) => return self.fail("The file picker is unavailable."),
        }
        self.input.active = true;
        true
    }

    fn draw(&self, canvas: &mut Canvas, theme: &Theme) {
        canvas.fill_rect(Rect::new(0, 0, WIDTH, HEIGHT), theme.bg);
        let badge = Rect::new(20, 17, 42, 42);
        canvas.fill_rounded_rect(badge, 9, theme.panel_alt);
        if let Some(icon) = &self.icon {
            canvas.draw_rgba_image(icon, badge.inset(5));
        } else {
            canvas.draw_ui_symbol_centered(badge, UiSymbol::Forward, theme.accent);
        }
        label(
            canvas,
            Rect::new(76, 15, 420, 24),
            "Run",
            FontRole::UiTitle,
            theme.text,
        );
        label(
            canvas,
            Rect::new(76, 40, 424, 24),
            "Open an application by name or executable path.",
            FontRole::UiRegular,
            theme.text_muted,
        );
        label(
            canvas,
            Rect::new(20, 78, 52, 34),
            "Open:",
            FontRole::UiLarge,
            theme.text,
        );
        self.input.draw_field(canvas, theme);
        self.input.draw_content(canvas, theme);
        button(canvas, theme, BROWSE, "Browse…", false, true);

        if !self.rows.is_empty() {
            canvas.fill_rounded_rect(RESULTS, 6, theme.panel);
            canvas.stroke_rounded_rect(RESULTS, 6, 1, theme.border);
            let first = self.first_visible_row();
            for (slot, row) in self
                .rows
                .iter()
                .skip(first)
                .take(completion::ROWS)
                .enumerate()
            {
                let rect = row_rect(slot);
                let selected = self.selected == Some(first + slot);
                if selected {
                    canvas.fill_rounded_rect(rect, 4, theme.chrome.selection);
                }
                let symbol = if row.directory {
                    UiSymbol::Folder
                } else if row.app {
                    UiSymbol::FilesApp
                } else {
                    UiSymbol::File
                };
                canvas.draw_ui_symbol_centered(
                    Rect::new(rect.x + 3, rect.y, 22, rect.h),
                    symbol,
                    theme.accent,
                );
                label(
                    canvas,
                    Rect::new(rect.x + 30, rect.y, 230, rect.h),
                    &row.value,
                    FontRole::UiMedium,
                    theme.text,
                );
                label(
                    canvas,
                    Rect::new(rect.x + 270, rect.y, 142, rect.h),
                    row.description,
                    FontRole::UiRegular,
                    theme.text_muted,
                );
            }
        } else {
            label(
                canvas,
                Rect::new(76, 126, 422, 22),
                "Type to find applications or start with / or ~/ for paths.",
                FontRole::UiRegular,
                theme.text_muted,
            );
            label(
                canvas,
                Rect::new(76, 153, 422, 22),
                "Tab completes · ↑ / ↓ select · Esc dismisses",
                FontRole::UiRegular,
                theme.text_muted,
            );
            label(
                canvas,
                Rect::new(76, 180, 422, 22),
                "With an empty field, press ↑ for recent applications.",
                FontRole::UiRegular,
                theme.text_muted,
            );
        }
        let shield = if self.admin.checked {
            theme.accent
        } else {
            theme.text_muted
        };
        for (index, line) in [14, 14, 14, 14, 12, 10, 6, 2].into_iter().enumerate() {
            canvas.hline(27 - line as i32 / 2, 244 + index as i32 * 2, line, shield);
            canvas.hline(27 - line as i32 / 2, 245 + index as i32 * 2, line, shield);
        }
        self.admin.draw(canvas, theme);
        if let Some((status, error)) = self.status {
            label(
                canvas,
                STATUS,
                status,
                FontRole::UiMedium,
                if error {
                    theme.danger
                } else {
                    theme.text_muted
                },
            );
        } else if self.admin.checked {
            label(
                canvas,
                STATUS,
                "Administrative launch requires system authorization.",
                FontRole::UiRegular,
                theme.text_muted,
            );
        }
        button(
            canvas,
            theme,
            CLEAR,
            "Clear history",
            false,
            !self.loading_history,
        );
        button(
            canvas,
            theme,
            PALETTE,
            if self.light {
                "Dark mode"
            } else {
                "Light mode"
            },
            false,
            true,
        );
        button(canvas, theme, CANCEL, "Cancel", false, true);
        button(
            canvas,
            theme,
            RUN,
            "Run",
            true,
            !self.input.value().trim().is_empty(),
        );
        self.input.draw_context_menu(canvas, theme);
    }

    fn local_event(&self, event: Event) -> Event {
        let x = |x: i32| ((i64::from(x) * i64::from(WIDTH)) / i64::from(self.pixel_width)) as i32;
        let y = |y: i32| ((i64::from(y) * i64::from(HEIGHT)) / i64::from(self.pixel_height)) as i32;
        match event {
            Event::Click { x: px, y: py } => Event::click(x(px), y(py)),
            Event::MouseDown {
                x: px,
                y: py,
                button,
            } => Event::mouse_down(x(px), y(py), button),
            Event::MouseUp {
                x: px,
                y: py,
                button,
            } => Event::mouse_up(x(px), y(py), button),
            Event::MouseMove { x: px, y: py } => Event::mouse_move(x(px), y(py)),
            _ => event,
        }
    }
}

impl App for Runner {
    fn on_ready(&mut self) -> bool {
        self.worker = completion::start();
        self.loading_history = self.worker;
        self.icon = sunlight_ui::image::simg::decode(include_bytes!(
            "../../../docs/images/simg_v2_proof/system-run.simg"
        ))
        .ok();
        self.icon.is_some()
    }

    fn poll_timeout_ms(&self) -> u64 {
        if self.pending || self.loading_history {
            20
        } else {
            200
        }
    }

    fn view(&mut self, canvas: &mut Canvas, _: &Theme) {
        let theme = if self.light {
            Theme::sunlight_light()
        } else {
            Theme::sunlight_dark()
        };
        if self.logical.is_empty() {
            self.draw(canvas, &theme);
            return;
        }
        let mut pixels = core::mem::take(&mut self.logical);
        self.draw(&mut Canvas::new(&mut pixels, WIDTH, WIDTH, HEIGHT), &theme);
        for row in 0..canvas.height {
            for column in 0..canvas.width {
                let source_x = column * WIDTH / canvas.width;
                let source_y = row * HEIGHT / canvas.height;
                canvas.pixels[(row * canvas.stride + column) as usize] =
                    pixels[(source_y * WIDTH + source_x) as usize];
            }
        }
        self.logical = pixels;
    }

    fn update(&mut self, event: Event) -> bool {
        let event = self.local_event(event);
        let updated = self.receive();
        if event == Event::Tick {
            return updated;
        }
        if matches!(event, Event::FocusChanged { focused: true }) {
            self.input.active = true;
            return true;
        }
        if matches!(event, Event::FocusChanged { focused: false }) {
            self.dismiss();
        }
        let before = String::from(self.input.value());
        if self.input.context_menu_open() && self.input.update(event) {
            if self.input.value() != before {
                self.status = None;
                self.query(false);
            }
            return true;
        }
        if DesktopShortcut::from_event(event) == Some(DesktopShortcut::Quit) {
            request_close();
            return false;
        }
        if let Event::KeyPress {
            keycode,
            pressed: true,
            ctrl,
            shift,
            alt: false,
            super_key: false,
            ..
        } = event
        {
            match (keycode, ctrl, shift) {
                (0x01, false, false) => {
                    if !self.dismiss() {
                        request_close();
                    }
                    return true;
                }
                (0x1c, false, false) | (0x1c, true, true) => {
                    return if let Some(index) = self.selected {
                        self.choose(index, true, ctrl)
                    } else {
                        self.launch(ctrl)
                    };
                }
                (0x0f, false, false) if !self.rows.is_empty() => {
                    return self.choose(self.selected.unwrap_or(0), false, false)
                }
                (0x48 | 0x50, false, false) => return self.navigate(keycode == 0x48),
                (0x0e, false, _) => {
                    let changed = self.input.update(Event::Key('\u{8}'));
                    if changed {
                        self.status = None;
                        self.query(false);
                    }
                    return changed || updated;
                }
                _ => {}
            }
        }
        if let Event::Click { x, y } = event {
            let point = Point::new(x, y);
            let first = self.first_visible_row();
            let visible = self.rows.len().saturating_sub(first).min(completion::ROWS);
            if let Some(slot) = (0..visible).find(|&slot| row_rect(slot).contains(point)) {
                return self.choose(first + slot, false, false);
            }
            if BROWSE.contains(point) {
                return self.browse();
            }
            if CANCEL.contains(point) {
                request_close();
                return false;
            }
            if RUN.contains(point) && !self.input.value().trim().is_empty() {
                return self.launch(false);
            }
            if PALETTE.contains(point) {
                self.light = !self.light;
                return true;
            }
            if CLEAR.contains(point) && !self.loading_history {
                if completion::save_history(&[]) {
                    self.history.clear();
                    self.dismiss();
                    self.status = Some(("Recent applications cleared.", false));
                } else {
                    self.status = Some(("History storage is unavailable.", true));
                }
                return true;
            }
            if self.admin.update(event) {
                self.status = None;
                return true;
            }
        }
        let changed = self.input.update(event);
        if self.input.value() != before {
            self.status = None;
            self.query(false);
        }
        changed || updated
    }
}

fn row_rect(index: usize) -> Rect {
    Rect::new(
        RESULTS.x + 2,
        RESULTS.y + 2 + 28 * index as i32,
        RESULTS.w - 4,
        28,
    )
}

fn label(
    canvas: &mut Canvas,
    rect: Rect,
    text: &str,
    role: FontRole,
    color: sunlight_ui::theme::Color,
) {
    let mut clip = canvas.sub_canvas(rect);
    draw_text_vcenter(&mut clip, text, 0, 0, rect.h, &TextStyle::new(role, color));
}

fn button(
    canvas: &mut Canvas,
    theme: &Theme,
    rect: Rect,
    text: &str,
    primary: bool,
    enabled: bool,
) {
    let mut button = if primary {
        Button::new(rect, text)
    } else {
        Button::secondary(rect, text)
    }
    .with_font(&BUTTON);
    if !enabled {
        button.state = ButtonState::Disabled;
    }
    button.draw(canvas, theme);
}

fn launch_error(error: LaunchError) -> &'static str {
    match error {
        LaunchError::AppNotFound | LaunchError::SpawnFailed(libc::Errno::NoEntry) => {
            "No application was found at that name or path."
        }
        LaunchError::PermissionDenied | LaunchError::SpawnFailed(libc::Errno::Access) => {
            "Permission denied. Check access and executable permissions."
        }
        LaunchError::InvalidCommand => "Enter a valid application name or executable path.",
        LaunchError::TooManyArgs | LaunchError::ArgTooLong => {
            "The command has too many arguments or an argument is too long."
        }
        LaunchError::InvalidBundle | LaunchError::MissingEntry => {
            "The application bundle is incomplete or invalid."
        }
        LaunchError::UnsupportedBundleFormat | LaunchError::UnsupportedRuntime => {
            "This application format or runtime is unsupported."
        }
        LaunchError::DisplayUnavailable => "Display is unavailable.",
        LaunchError::SpawnFailed(_) => {
            "The application could not start. Check the executable format."
        }
    }
}

#[no_mangle]
pub extern "C" fn _start(argc: u64, argv: *const *const u8, envp: *const *const u8) -> ! {
    libc::env::init(envp);
    libc::launch_trace::init_from_argv(argc, argv);
    let metrics = sunlight_ipc::nameserver_lookup("display_server")
        .and_then(sunlight_ipc::query_display_metrics);
    let one = sunlight_ipc::display_metrics::SCALE_FP_ONE;
    let scale = metrics.map_or(one, |metrics| {
        metrics
            .scale_fp
            .min(metrics.width_px.saturating_sub(24) * one / WIDTH)
            .min(metrics.height_px.saturating_sub(78) * one / HEIGHT)
            .clamp(one / 2, 2 * one)
    });
    let (width, height) = (WIDTH * scale / one, HEIGHT * scale / one);
    let config = WindowConfig {
        width,
        height,
        title: "Run",
        decoration: WindowDecoration::CompactClose,
    };
    let flags = SgpMsg::config_flags::DIALOG | SgpMsg::config_flags::CENTER_WINDOW;
    let Some(mut window) = Window::connect_with_flags(config, flags) else {
        ProcessExit::exit(1)
    };
    window.use_physical_keyboard_controls();
    let size = [width as i32, height as i32];
    let _ = window.set_size_hints(sunlight_ipc::sgp::SizeHints {
        min: size,
        max: size,
    });
    window.run(&mut Runner::new(width, height));
    ProcessExit::exit(0);
}
