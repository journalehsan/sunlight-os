#![cfg_attr(any(target_os = "none", target_os = "sunlightos"), no_std)]
#![cfg_attr(any(target_os = "none", target_os = "sunlightos"), no_main)]

extern crate alloc;

use alloc::string::String;
use sun_font::{draw_text_centered, FontRole, TextStyle};
#[cfg(any(target_os = "none", target_os = "sunlightos"))]
use sunlight_ipc::{
    debug_log,
    launch_trace::{self, LaunchSource, LaunchTrace},
    ProcessExit,
};
#[cfg(any(target_os = "none", target_os = "sunlightos"))]
use sunlight_libc::launch_trace::init_from_argv;
use sunlight_ui::{
    request_close, widgets::Button, App, Canvas, Color, DesktopShortcut, Event, Point, Rect, Theme,
    WindowAction, WindowConfig, WindowDecoration,
};
use sunlight_ui_media::{Command, Controller, MediaPlayer, Response, Source, State};
#[cfg(target_os = "linux")]
mod hosted;
const WIN_W: u32 = 800;
const WIN_H: u32 = 520;

#[cfg(any(target_os = "none", target_os = "sunlightos"))]
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    debug_log("[SCENE] panic\n");
    ProcessExit::exit(1)
}

#[cfg(any(target_os = "none", target_os = "sunlightos", test))]
fn document(args: &[&str]) -> Option<String> {
    let mut paths = args
        .iter()
        .skip(1)
        .filter(|arg| !arg.starts_with("--sunlight-launch="));
    let path = *paths.next()?;
    (paths.next().is_none()
        && path.starts_with('/')
        && path.len() < sunlight_libc::MAX_PATH
        && !path.as_bytes().contains(&0))
    .then(|| String::from(path))
}

#[cfg(any(target_os = "none", target_os = "sunlightos", test))]
fn video_request(initial_dir: Option<String>) -> sunlight_dialogs::OpenFileRequest {
    sunlight_dialogs::OpenFileRequest {
        title: "Open MJPEG Video".into(),
        initial_dir,
        allowed_mime_types: alloc::vec!["video/avi".into(), "video/x-msvideo".into()],
        allowed_extensions: alloc::vec!["avi".into()],
        allow_multiple: false,
        show_preview: true,
        confirm_button_label: Some("Open".into()),
    }
}

struct SceneApp {
    session: sunlight_ui_media::VideoSessionLink,
    bounds: Rect,
    player: MediaPlayer,
    transport: Controller,
    error: Option<&'static str>,
    action: Option<WindowAction>,
    #[cfg(target_os = "linux")]
    picker: Option<(hosted::Picker, bool)>,
    #[cfg(target_os = "linux")]
    trace: Option<std::time::Instant>,
}

impl SceneApp {
    fn new() -> Self {
        Self {
            bounds: Rect::new(0, 0, WIN_W, WIN_H),
            player: MediaPlayer::default(),
            transport: Controller::default(),
            session: Default::default(),
            error: None,
            action: None,
            #[cfg(target_os = "linux")]
            picker: None,
            #[cfg(target_os = "linux")]
            trace: std::env::var_os("SUNSCENE_TRACE").map(|_| std::time::Instant::now()),
        }
    }

    fn state(&self) -> State {
        self.transport.snapshot().state
    }

    fn start(&mut self, path: String) {
        self.session = sunlight_ui_media::VideoSessionLink::scene(&path);
        #[cfg(any(target_os = "none", target_os = "sunlightos"))]
        let source = Source::video(move |token| {
            sunlight_media::source::NativeFile::open(path.as_bytes(), token)
        });
        #[cfg(target_os = "linux")]
        let source = Source::video(move |_| sunlight_ui_media::LocalFile::open(&path));
        self.error = self
            .transport
            .load(source)
            .err()
            .map(|_| "Cannot load video");
    }

    fn poll(&mut self) -> bool {
        // Only a new load autoplays. Stop also publishes Ready.
        let loading = self.state() == State::Loading;
        let changed = self.transport.poll();
        if let Some(command) = self.session.sync(self.transport.snapshot(), true) {
            self.send(command);
            return true;
        }
        if !changed {
            return false;
        }
        if loading && self.state() == State::Ready {
            self.send(Command::Play);
        }
        true
    }

    fn send(&mut self, command: Command) {
        if self.transport.command(command).is_err() {
            self.error = Some("Player busy. Try again.");
        }
    }

    #[cfg(any(target_os = "none", target_os = "sunlightos"))]
    fn pick() -> Result<Option<String>, ()> {
        use sunlight_dialogs::{DialogClient, DialogRequest, DialogResult};
        // dialogd validates readability and falls back to Home.
        let initial_dir = sunlight_libc::file_ops::home().map(|mut home| {
            home.push_str("/Videos");
            home
        });
        let request = DialogRequest::OpenFile(video_request(initial_dir));
        match DialogClient::new().show_native(&request) {
            Ok(DialogResult::FileSelected(path)) => Ok(Some(path)),
            Ok(DialogResult::Cancel | DialogResult::Cancelled | DialogResult::Dismissed) => {
                Ok(None)
            }
            _ => Err(()),
        }
    }

    fn open_file_dialog(&mut self) {
        let resume = self.state() == State::Playing;
        if resume {
            self.send(Command::Pause);
        }
        #[cfg(target_os = "linux")]
        let result = match hosted::Picker::open() {
            Ok(picker) => {
                self.picker = Some((picker, resume));
                return;
            }
            Err(_) => Err(()),
        };
        #[cfg(any(target_os = "none", target_os = "sunlightos"))]
        let result = Self::pick();
        self.finish_dialog(result, resume);
    }

    fn finish_dialog(&mut self, result: Result<Option<String>, ()>, resume: bool) {
        match result {
            Ok(Some(path)) => return self.start(path),
            Ok(None) => {}
            Err(()) => self.error = Some("Open Video dialog unavailable"),
        }
        if resume {
            self.send(Command::Play);
        }
    }

    fn open_button(&self) -> Button<'static> {
        let mut open = Button::secondary(
            Rect::new(
                self.bounds.w.saturating_sub(80) as i32,
                self.bounds.h.saturating_sub(36) as i32,
                72,
                28,
            ),
            "Open",
        );
        open.primary = !self.transport.snapshot().can_play();
        open
    }
    fn compact(&self) -> bool {
        self.bounds.w < 320 || self.bounds.h < 96
    }
}

impl App for SceneApp {
    fn view(&mut self, canvas: &mut Canvas, theme: &Theme) {
        self.bounds = Rect::new(0, 0, canvas.width, canvas.height);
        let s = self.transport.snapshot();
        let mut palette = theme.clone();
        if s.picture.is_some() {
            palette.bg = Color::rgb(0, 0, 0);
        }
        let mut area = self.bounds;
        if self.compact() {
            canvas.fill_rect(area, theme.panel);
            area.h = area.h.saturating_sub(44);
            canvas.fill_rect(area, palette.bg);
            self.player.view.draw(canvas, area, area, s, None);
        } else {
            self.player.draw(canvas, self.bounds, &palette, s);
            area.h -= 96;
        }
        if let Some(message) = self
            .error
            .or(s.error)
            .or_else(|| (s.state == State::Idle).then_some("Open an MJPEG AVI video"))
        {
            let panel = Rect::new(
                0,
                area.h.saturating_sub(40) as i32 / 2,
                area.w,
                area.h.min(40),
            );
            canvas.fill_rect(panel, theme.bg);
            draw_text_centered(
                canvas,
                panel,
                message,
                &TextStyle::new(
                    FontRole::UiMedium,
                    if self.error.is_some() || s.error.is_some() {
                        theme.danger
                    } else {
                        theme.text
                    },
                ),
            );
        }
        self.open_button().draw(canvas, theme);
        #[cfg(target_os = "linux")]
        if let Some(epoch) = self.trace {
            let counts = s.video_counts;
            eprintln!(
                "scene {} {:?} {} {} {} {} {}x{}",
                epoch.elapsed().as_micros(),
                s.state,
                s.position_ms,
                counts.decoded,
                counts.published,
                counts.dropped,
                canvas.width,
                canvas.height
            );
        }
    }

    fn update(&mut self, event: Event) -> bool {
        if DesktopShortcut::from_event(event) == Some(DesktopShortcut::Quit) {
            return self.close_requested();
        }
        let changed = self.poll();
        #[cfg(target_os = "linux")]
        if let Some((picker, resume)) = self.picker.as_mut() {
            let result = match picker.poll() {
                Ok(None) => return changed,
                Ok(Some(path)) => Ok(path),
                Err(()) => Err(()),
            };
            let resume = *resume;
            self.picker = None;
            self.finish_dialog(result, resume);
            return true;
        }
        if matches!(event, Event::Key(_) | Event::Click { .. }) {
            self.error = None;
        }
        match event {
            Event::Click { x, y } if self.open_button().rect.contains(Point::new(x, y)) => {
                self.open_file_dialog()
            }
            Event::Key('o' | 'O') => self.open_file_dialog(),
            Event::Key('s' | 'S') if self.transport.snapshot().can_play() => {
                self.send(Command::Stop)
            }
            Event::Key('f' | 'F') => self.action = Some(WindowAction::MaximizeToggle),
            Event::Key('\u{1b}')
            | Event::KeyPress {
                keycode: 1,
                pressed: true,
                ..
            } => return self.close_requested(),
            _ => {
                // Keep keyboard transport available below the composite minimum.
                let bounds = if self.compact() && matches!(event, Event::Key(_)) {
                    Rect::new(0, 0, 320, 96)
                } else {
                    self.bounds
                };
                match self.player.update(event, bounds, &mut self.transport) {
                    Ok(Response::Ignored) => return changed,
                    Err(_) => self.error = Some("Player busy. Try again."),
                    _ => {}
                }
            }
        }
        true
    }

    fn take_window_action(&mut self) -> Option<WindowAction> {
        self.action.take()
    }
    fn close_requested(&mut self) -> bool {
        self.transport.close();
        request_close();
        false
    }
    fn poll_timeout_ms(&self) -> u64 {
        match self.state() {
            State::Loading | State::Playing | State::Ready => 10,
            _ => 100,
        }
    }
}
#[cfg(any(target_os = "none", target_os = "sunlightos"))]
#[no_mangle]
pub extern "C" fn _start(argc: u64, argv: *const *const u8, _envp: *const *const u8) -> ! {
    init_from_argv(argc, argv);
    let trace = launch_trace::current().unwrap_or(LaunchTrace::new(0, LaunchSource::Unknown, 0));
    launch_trace::log_phase_now(
        trace,
        "app=sunlight-scene",
        "app_main_started",
        Some(sunlight_ipc::getpid()),
    );
    let mut app = SceneApp::new();
    let Some(mut window) = sunlight_ui::Window::connect(WindowConfig {
        width: WIN_W,
        height: WIN_H,
        title: "Sunlight Scene",
        decoration: WindowDecoration::Normal,
    }) else {
        ProcessExit::exit(1)
    };
    let mut args = [""; sunlight_libc::MAX_ARGS];
    // SAFETY: kernel startup argv, scanned only up to the native path limit.
    let count = unsafe {
        sunlight_libc::crt0::collect_utf8_args(argc, argv, &mut args, sunlight_libc::MAX_PATH)
    };
    if let Some(path) = document(&args[..count]) {
        app.start(path);
    }
    window.run(&mut app);
    drop(app);
    drop(window);
    ProcessExit::exit(0)
}

#[cfg(target_os = "linux")]
fn main() -> Result<(), String> {
    let mut app = SceneApp::new();
    if let Some(path) = std::env::args().nth(1) {
        app.start(path);
    }
    sunlight_ui::wayland::run(
        &mut app,
        WindowConfig {
            width: WIN_W,
            height: WIN_H,
            title: "Sunlight Scene",
            decoration: WindowDecoration::Normal,
        },
    )
    .map_err(|error| error.to_string())
}

#[cfg(not(any(target_os = "none", target_os = "sunlightos", target_os = "linux")))]
fn main() {}

#[cfg(test)]
mod tests;
