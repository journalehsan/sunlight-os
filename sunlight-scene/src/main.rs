#![cfg_attr(any(target_os = "none", target_os = "sunlightos"), no_std)]
#![cfg_attr(any(target_os = "none", target_os = "sunlightos"), no_main)]

extern crate alloc;

use alloc::string::String;
use core::fmt::Write;
use sun_font::{draw_text, draw_text_centered, FontRole, TextStyle};
use sunlight_media::{
    avi::AviDemuxer,
    generation::{Generation, PlaybackGenerations},
    source::{BufferedSource, MemorySource},
    video::{DecodedFrame, VideoFramePool},
};
use sunlight_ui::{
    request_close, App, Canvas, Color, DesktopShortcut, Event, Point, Rect, Theme, WindowAction,
    WindowConfig, WindowDecoration,
};

#[cfg(any(target_os = "none", target_os = "sunlightos"))]
use sunlight_ipc::{
    debug_log,
    launch_trace::{self, LaunchSource, LaunchTrace},
    monotonic_millis, ProcessExit,
};
#[cfg(any(target_os = "none", target_os = "sunlightos"))]
use sunlight_libc::launch_trace::init_from_argv;
#[cfg(any(target_os = "none", target_os = "sunlightos"))]
use sunlight_media::source::NativeFile;

const SAMPLE_PATH: &str = "/usr/share/sunlightos/media/sunlight-scene-sample.avi";
const SAMPLE_BYTES: &[u8] = include_bytes!("../../assets/video/sunlight-scene-sample.avi");
const WIN_W: u32 = 900;
const WIN_H: u32 = 620;
const TITLE_H: u32 = 48;
const CONTROL_H: u32 = 84;
const IDLE_HIDE_MS: u64 = 2_500;
const AMBER: Color = Color::rgb(0xff, 0xa2, 0x00);
const GRAPHITE: Color = Color::rgb(0x1b, 0x1a, 0x1f);

#[cfg(any(target_os = "none", target_os = "sunlightos"))]
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    debug_log("[SCENE] panic\n");
    ProcessExit::exit(1)
}

enum Decoder {
    #[cfg(any(target_os = "none", target_os = "sunlightos"))]
    Native(AviDemuxer<NativeFile>),
    Host(AviDemuxer<MemorySource<'static>>),
}

impl Decoder {
    fn next(
        &mut self,
        pool: &VideoFramePool,
        session: &mut PlaybackGenerations,
    ) -> Result<Option<(DecodedFrame, u64)>, &'static str> {
        match self {
            #[cfg(any(target_os = "none", target_os = "sunlightos"))]
            Self::Native(avi) => next_frame(avi, pool, session),
            Self::Host(avi) => next_frame(avi, pool, session),
        }
    }
}

fn next_frame<S: sunlight_media::source::MediaSource>(
    avi: &mut AviDemuxer<S>,
    pool: &VideoFramePool,
    session: &mut PlaybackGenerations,
) -> Result<Option<(DecodedFrame, u64)>, &'static str> {
    let Some(packet) = avi
        .next_packet()
        .map_err(|_| "Could not read video packet")?
    else {
        return Ok(None);
    };
    let pts = packet.pts;
    let pending = pool
        .decode_mjpeg(&packet)
        .map_err(|_| "Could not decode video frame")?;
    let frame = pending
        .publish(&mut *session, |frame| frame)
        .map_err(|_| "Stale video frame")?;
    let millis = (pts.ticks.max(0) as u64)
        .saturating_mul(1_000)
        .saturating_mul(pts.base.numerator() as u64)
        / pts.base.denominator() as u64;
    Ok(Some((frame, millis)))
}

struct SceneApp {
    width: u32,
    height: u32,
    decoder: Option<Decoder>,
    frame: Option<DecodedFrame>,
    pool: VideoFramePool,
    generations: PlaybackGenerations,
    playing: bool,
    ended: bool,
    position_ms: u64,
    duration_ms: u64,
    frame_interval_ms: u64,
    next_frame_ms: u64,
    last_input_ms: u64,
    overlays_visible: bool,
    hover: Option<usize>,
    action: Option<WindowAction>,
    error: Option<&'static str>,
    volume: u8,
    audio_available: bool,
    fullscreen_hint: bool,
}

impl SceneApp {
    fn new() -> Self {
        Self {
            width: WIN_W,
            height: WIN_H,
            decoder: None,
            frame: None,
            pool: VideoFramePool::default(),
            generations: PlaybackGenerations::new(),
            playing: false,
            ended: false,
            position_ms: 0,
            duration_ms: 5_000,
            frame_interval_ms: 42,
            next_frame_ms: 0,
            last_input_ms: 0,
            overlays_visible: true,
            hover: None,
            action: None,
            error: None,
            volume: 70,
            audio_available: false,
            fullscreen_hint: false,
        }
    }

    fn now_ms() -> u64 {
        #[cfg(any(target_os = "none", target_os = "sunlightos"))]
        {
            monotonic_millis()
        }
        #[cfg(not(any(target_os = "none", target_os = "sunlightos")))]
        {
            use std::sync::OnceLock;
            use std::time::Instant;
            static START: OnceLock<Instant> = OnceLock::new();
            START.get_or_init(Instant::now).elapsed().as_millis() as u64
        }
    }

    fn open_sample(&mut self) {
        self.open_path(SAMPLE_PATH);
    }

    #[cfg(any(target_os = "none", target_os = "sunlightos"))]
    fn open_file_dialog(&mut self) {
        use sunlight_dialogs::{DialogClient, DialogRequest, DialogResult, OpenFileRequest};
        let request = DialogRequest::OpenFile(OpenFileRequest {
            title: "Open Video".into(),
            initial_dir: None,
            allowed_mime_types: alloc::vec!["video/avi".into(), "video/x-msvideo".into()],
            allowed_extensions: alloc::vec!["avi".into()],
            allow_multiple: false,
            show_preview: true,
            confirm_button_label: Some("Open".into()),
        });
        match DialogClient::new().show_native(&request) {
            Ok(DialogResult::FileSelected(path)) => self.open_path(&path),
            Ok(DialogResult::Cancel | DialogResult::Cancelled | DialogResult::Dismissed) => {}
            Ok(DialogResult::Error(_)) | Err(_) => {
                self.error = Some("Open Video dialog is unavailable")
            }
            _ => self.error = Some("Open Video returned an unexpected result"),
        }
    }

    fn open_path(&mut self, path: &str) {
        self.generations.cancel();
        self.frame = None;
        self.position_ms = 0;
        self.ended = false;
        self.error = None;
        #[cfg(any(target_os = "none", target_os = "sunlightos"))]
        {
            let generation = self.generations.begin();
            match NativeFile::open(path.as_bytes(), &generation)
                .ok()
                .and_then(|file| BufferedSource::new(file).ok())
                .and_then(|source| AviDemuxer::buffered(source, &generation).ok())
            {
                Some(avi) => self.set_decoder(Decoder::Native(avi)),
                None => self.error = Some("Sunlight Media could not open this video"),
            }
        }
        #[cfg(not(any(target_os = "none", target_os = "sunlightos")))]
        {
            let generation = self.generations.begin();
            match BufferedSource::new(MemorySource::new(SAMPLE_BYTES))
                .ok()
                .and_then(|source| AviDemuxer::buffered(source, &generation).ok())
            {
                Some(avi) => self.set_decoder(Decoder::Host(avi)),
                None => self.error = Some("Host decoder could not open the bundled sample"),
            }
        }
    }

    fn set_decoder(&mut self, decoder: Decoder) {
        let meta = match &decoder {
            #[cfg(any(target_os = "none", target_os = "sunlightos"))]
            Decoder::Native(avi) => avi.metadata(),
            Decoder::Host(avi) => avi.metadata(),
        };
        self.duration_ms = meta
            .declared_duration
            .to_monotonic_millis(sunlight_media::timing::Rounding::Nearest)
            .unwrap_or(5_000);
        self.frame_interval_ms =
            ((meta.base.numerator() as u64 * 1_000) / meta.base.denominator() as u64).max(1);
        self.audio_available = meta.audio;
        self.decoder = Some(decoder);
        self.playing = true;
        self.next_frame_ms = 0;
    }

    fn progress(&self) -> u32 {
        if self.duration_ms == 0 {
            0
        } else {
            ((self.position_ms.min(self.duration_ms) * 1000) / self.duration_ms) as u32
        }
    }

    fn controls(&self) -> (Rect, Rect, Rect, Rect) {
        let y = self.height.saturating_sub(CONTROL_H) as i32;
        (
            Rect::new(24, y + 34, 44, 34),
            Rect::new(76, y + 34, 130, 34),
            Rect::new(self.width as i32 - 170, y + 34, 44, 34),
            Rect::new(self.width as i32 - 112, y + 34, 80, 34),
        )
    }

    fn touch(&mut self) {
        self.overlays_visible = true;
        self.last_input_ms = Self::now_ms();
    }

    fn rewind(&mut self, generation: &Generation) -> Result<(), &'static str> {
        match self.decoder.as_mut() {
            #[cfg(any(target_os = "none", target_os = "sunlightos"))]
            Some(Decoder::Native(avi)) => {
                avi.rewind(generation).map_err(|_| "Could not seek video")?
            }
            Some(Decoder::Host(avi)) => {
                avi.rewind(generation).map_err(|_| "Could not seek video")?
            }
            None => return Err("No video is open"),
        }
        Ok(())
    }

    fn seek_to(&mut self, target_ms: u64) {
        if self.decoder.is_none() {
            return;
        }
        let generation = self.generations.begin();
        if self.rewind(&generation).is_err() {
            self.error = Some("Could not seek video");
            self.playing = false;
            return;
        }
        self.frame = None;
        self.position_ms = 0;
        self.ended = false;
        loop {
            let next = match self.decoder.as_mut() {
                Some(decoder) => decoder.next(&self.pool, &mut self.generations),
                None => return,
            };
            match next {
                Ok(Some((frame, pts))) => {
                    self.frame = Some(frame);
                    self.position_ms = pts;
                    if pts >= target_ms {
                        break;
                    }
                }
                Ok(None) => {
                    self.playing = false;
                    self.ended = true;
                    break;
                }
                Err(error) => {
                    self.error = Some(error);
                    self.playing = false;
                    break;
                }
            }
        }
        self.next_frame_ms = Self::now_ms().saturating_add(self.frame_interval_ms);
    }

    fn seek_by(&mut self, delta_ms: i64) {
        let target = if delta_ms.is_negative() {
            self.position_ms.saturating_sub(delta_ms.unsigned_abs())
        } else {
            self.position_ms
                .saturating_add(delta_ms as u64)
                .min(self.duration_ms)
        };
        self.seek_to(target);
    }

    fn tick(&mut self) -> bool {
        #[cfg(not(any(target_os = "none", target_os = "sunlightos")))]
        let now = {
            use std::sync::OnceLock;
            use std::time::Instant;
            static START: OnceLock<Instant> = OnceLock::new();
            START.get_or_init(Instant::now).elapsed().as_millis() as u64
        };
        #[cfg(any(target_os = "none", target_os = "sunlightos"))]
        let now = monotonic_millis();
        let mut redraw = false;
        if self.playing && self.decoder.is_some() && now >= self.next_frame_ms {
            match self
                .decoder
                .as_mut()
                .unwrap()
                .next(&self.pool, &mut self.generations)
            {
                Ok(Some((frame, pts))) => {
                    self.frame = Some(frame);
                    self.position_ms = pts;
                    self.next_frame_ms = now.saturating_add(self.frame_interval_ms);
                    redraw = true;
                }
                Ok(None) => {
                    self.playing = false;
                    self.ended = true;
                    redraw = true;
                }
                Err(error) => {
                    self.playing = false;
                    self.error = Some(error);
                    redraw = true;
                }
            }
        }
        if self.playing
            && self.overlays_visible
            && now.saturating_sub(self.last_input_ms) > IDLE_HIDE_MS
        {
            self.overlays_visible = false;
            redraw = true;
        }
        redraw
    }

    fn draw_frame(&self, canvas: &mut Canvas) {
        let Some(frame) = self.frame.as_ref() else {
            return;
        };
        let layout = frame.layout();
        let bounds = Rect::new(
            0,
            TITLE_H as i32,
            self.width,
            self.height.saturating_sub(TITLE_H + CONTROL_H),
        );
        let scale_num = (bounds.w as u64 * 1_000 / layout.width() as u64)
            .min(bounds.h as u64 * 1_000 / layout.height() as u64) as u32;
        let draw_w = ((layout.width() as u64 * scale_num as u64) / 1_000) as i32;
        let draw_h = ((layout.height() as u64 * scale_num as u64) / 1_000) as i32;
        let left = bounds.x + (bounds.w as i32 - draw_w) / 2;
        let top = bounds.y + (bounds.h as i32 - draw_h) / 2;
        for y in 0..draw_h {
            let sy = (y as u64 * layout.height() as u64 / draw_h.max(1) as u64) as usize;
            for x in 0..draw_w {
                let sx = (x as u64 * layout.width() as u64 / draw_w.max(1) as u64) as usize;
                let idx = sy * layout.stride() + sx * 4;
                if let Some(pixel) = frame.pixels().get(idx..idx + 4) {
                    canvas.put_pixel(
                        left + x,
                        top + y,
                        Color(u32::from_le_bytes([pixel[0], pixel[1], pixel[2], 0xff])),
                    );
                }
            }
        }
    }

    fn draw_controls(&self, canvas: &mut Canvas, theme: &Theme) {
        if !self.overlays_visible {
            return;
        }
        let y = self.height.saturating_sub(CONTROL_H);
        canvas.fill_rect(
            Rect::new(0, y as i32, self.width, CONTROL_H),
            Color::rgba(20, 18, 20, 220),
        );
        let bar = Rect::new(24, y as i32 + 14, self.width.saturating_sub(48), 6);
        canvas.fill_rounded_rect(bar, 3, theme.border);
        let filled = Rect::new(
            bar.x,
            bar.y,
            bar.w.saturating_mul(self.progress()) / 1000,
            bar.h,
        );
        canvas.fill_rounded_rect(filled, 3, AMBER);
        let (play, time, volume, full) = self.controls();
        canvas.fill_rounded_rect(play, 7, Color::rgba(48, 45, 50, 230));
        canvas.draw_text_centered(play, if self.playing { "Ⅱ" } else { "▶" }, theme.text);
        let mut time_text = String::new();
        let _ = write!(
            time_text,
            "{} / {}",
            fmt_ms(self.position_ms),
            fmt_ms(self.duration_ms)
        );
        draw_text(
            canvas,
            &time_text,
            time.x,
            time.y + 8,
            &TextStyle::new(FontRole::UiSmall, theme.text),
        );
        if self.audio_available {
            draw_text(
                canvas,
                "🔊",
                volume.x,
                volume.y + 8,
                &TextStyle::new(FontRole::UiSmall, theme.text),
            );
            canvas.fill_rounded_rect(
                Rect::new(volume.x + 30, volume.y + 13, 70, 6),
                3,
                theme.border,
            );
            canvas.fill_rounded_rect(
                Rect::new(
                    volume.x + 30,
                    volume.y + 13,
                    70 * self.volume as u32 / 100,
                    6,
                ),
                3,
                AMBER,
            );
        } else {
            draw_text(
                canvas,
                "Silent sample",
                volume.x,
                volume.y + 8,
                &TextStyle::new(FontRole::UiSmall, theme.text_muted),
            );
        }
        canvas.fill_rounded_rect(full, 7, Color::rgba(48, 45, 50, 230));
        canvas.draw_text_centered(full, "⛶", theme.text);
    }
}

fn fmt_ms(ms: u64) -> String {
    let mut text = String::new();
    let _ = write!(text, "{}:{:02}", ms / 60_000, (ms / 1_000) % 60);
    text
}

impl App for SceneApp {
    fn view(&mut self, canvas: &mut Canvas, theme: &Theme) {
        self.width = canvas.width;
        self.height = canvas.height;
        canvas.fill_rect(Rect::new(0, 0, self.width, self.height), GRAPHITE);
        self.draw_frame(canvas);
        canvas.fill_rect(
            Rect::new(0, 0, self.width, TITLE_H),
            Color::rgba(30, 28, 34, 235),
        );
        draw_text(
            canvas,
            "Sunlight Scene",
            22,
            15,
            &TextStyle::new(FontRole::UiMedium, theme.text),
        );
        draw_text(
            canvas,
            "▣",
            170,
            15,
            &TextStyle::new(FontRole::UiMedium, AMBER),
        );
        let right = self.width as i32 - 132;
        for (x, label) in [
            (right, "—"),
            (right + 42, if self.fullscreen_hint { "❐" } else { "□" }),
            (right + 84, "×"),
        ] {
            let button = Rect::new(x, 8, 34, 32);
            canvas.fill_rounded_rect(button, 6, Color::rgba(48, 45, 50, 220));
            canvas.draw_text_centered(button, label, theme.text);
        }
        if self.decoder.is_none() {
            let panel = Rect::new(
                0,
                TITLE_H as i32,
                self.width,
                self.height.saturating_sub(TITLE_H),
            );
            canvas.fill_rect(panel, Color::rgb(36, 33, 39));
            draw_text_centered(
                canvas,
                Rect::new(0, self.height as i32 / 2 - 30, self.width, 40),
                "Open Video…",
                &TextStyle::new(FontRole::UiLarge, theme.text),
            );
            draw_text_centered(
                canvas,
                Rect::new(0, self.height as i32 / 2 + 18, self.width, 28),
                "The bundled Sunlight Scene sample is ready",
                &TextStyle::new(FontRole::UiSmall, theme.text_muted),
            );
        }
        if let Some(error) = self.error {
            draw_text(
                canvas,
                error,
                24,
                self.height as i32 - CONTROL_H as i32 - 12,
                &TextStyle::new(FontRole::UiSmall, theme.danger),
            );
        }
        self.draw_controls(canvas, theme);
    }

    fn update(&mut self, event: Event) -> bool {
        match event {
            Event::Tick => self.tick(),
            Event::MouseMove { x, y } => {
                self.touch();
                self.hover = Some(if self.controls().0.contains(Point::new(x, y)) {
                    0
                } else {
                    99
                });
                true
            }
            Event::MouseDown { x, y, button: 0 } => {
                let point = Point::new(x, y);
                let right = self.width as i32 - 132;
                if y < TITLE_H as i32 {
                    if x < right {
                        self.action = Some(WindowAction::Drag);
                    } else if x < right + 42 {
                        self.action = Some(WindowAction::Minimize);
                    } else if x < right + 84 {
                        self.fullscreen_hint = !self.fullscreen_hint;
                        self.action = Some(WindowAction::MaximizeToggle);
                    } else {
                        self.action = Some(WindowAction::Close);
                    }
                    return false;
                }
                let seek = Rect::new(
                    24,
                    self.height as i32 - CONTROL_H as i32 + 10,
                    self.width.saturating_sub(48),
                    14,
                );
                if seek.contains(point) && self.decoder.is_some() {
                    let offset = (x - seek.x).clamp(0, seek.w as i32) as u64;
                    self.seek_to(offset.saturating_mul(self.duration_ms) / seek.w.max(1) as u64);
                    self.touch();
                    return true;
                }
                false
            }
            Event::Click { x, y } => {
                self.touch();
                let point = Point::new(x, y);
                let (play, _, _, full) = self.controls();
                if self.decoder.is_none() {
                    #[cfg(any(target_os = "none", target_os = "sunlightos"))]
                    self.open_file_dialog();
                    #[cfg(not(any(target_os = "none", target_os = "sunlightos")))]
                    self.open_sample();
                    return true;
                }
                if play.contains(point) {
                    self.playing = !self.playing;
                    if self.ended {
                        self.open_sample();
                    }
                    return true;
                }
                if full.contains(point) {
                    self.fullscreen_hint = !self.fullscreen_hint;
                    self.action = Some(WindowAction::MaximizeToggle);
                    return false;
                }
                false
            }
            Event::Key(' ') => {
                self.touch();
                self.playing = !self.playing;
                true
            }
            Event::Key('f') | Event::Key('F') => {
                self.fullscreen_hint = !self.fullscreen_hint;
                self.action = Some(WindowAction::MaximizeToggle);
                false
            }
            Event::KeyPress {
                keycode: 0x4b,
                pressed: true,
                ..
            } => {
                self.touch();
                self.seek_by(-500);
                true
            }
            Event::KeyPress {
                keycode: 0x4d,
                pressed: true,
                ..
            } => {
                self.touch();
                self.seek_by(500);
                true
            }
            Event::KeyPress {
                keycode: 0x01,
                pressed: true,
                ..
            } => {
                if self.fullscreen_hint {
                    self.fullscreen_hint = false;
                    self.action = Some(WindowAction::MaximizeToggle);
                    false
                } else {
                    request_close();
                    true
                }
            }
            _ => false,
        }
    }

    fn take_window_action(&mut self) -> Option<WindowAction> {
        self.action.take()
    }

    fn desktop_shortcut(&mut self, shortcut: DesktopShortcut) -> Option<bool> {
        match shortcut {
            DesktopShortcut::Quit => {
                request_close();
                Some(true)
            }
            _ => None,
        }
    }

    fn poll_timeout_ms(&self) -> u64 {
        16
    }

    fn window_event(&mut self, event: sunlight_ui::WindowEvent) -> bool {
        if let sunlight_ui::WindowEvent::Resized { width, height } = event {
            self.width = width;
            self.height = height;
            true
        } else {
            false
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
        decoration: WindowDecoration::Client,
    }) else {
        ProcessExit::exit(1)
    };
    window.run(&mut app);
    ProcessExit::exit(0)
}

#[cfg(target_os = "linux")]
fn main() -> Result<(), String> {
    let mut app = SceneApp::new();
    sunlight_ui::wayland::run(
        &mut app,
        WindowConfig {
            width: WIN_W,
            height: WIN_H,
            title: "Sunlight Scene",
            decoration: WindowDecoration::Client,
        },
    )
    .map_err(|error| error.to_string())
}

#[cfg(not(any(target_os = "none", target_os = "sunlightos", target_os = "linux")))]
fn main() {}
