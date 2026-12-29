#![cfg_attr(target_os = "none", no_std)]
#![cfg_attr(target_os = "none", no_main)]
extern crate alloc;
use alloc::string::String;
use sunlight_ui::{
    widgets::Button, App, Canvas, Event, Point, Rect, Theme, WindowConfig, WindowDecoration,
};
use sunlight_ui_media::*;
#[cfg(target_os = "linux")]
mod alsa;

fn video(path: String) -> Source {
    #[cfg(target_os = "linux")]
    return Source::video(move |_| LocalFile::open(&path));
    #[cfg(target_os = "none")]
    return Source::video(move |g| sunlight_media::source::NativeFile::open(path.as_bytes(), g));
}
fn audio(_null: bool) -> Source {
    #[cfg(target_os = "none")]
    return Source::audio_file("/usr/share/sunlightos/media/melody-mina-sample.wav".into());
    #[cfg(target_os = "linux")]
    return Source::wav(move || {
        let file =
            LocalFile::open("assets/sounds/melody-mina-sample-48k-stereo.wav").map_err(|_| {
                sunlight_media::MediaError::new(sunlight_media::MediaErrorKind::FileOpen, 0)
            })?;
        Ok((file, alsa::Output::open(_null)?))
    });
}

struct Demo {
    custom: Controller,
    standard: Controller,
    player: MediaPlayer,
    second: String,
    light: bool,
    bounds: Rect,
    smoke: bool,
    pausing: bool,
    painted: usize,
}
impl Demo {
    fn new(first: String, second: String, smoke: bool) -> Self {
        let mut custom = Controller::default();
        let mut standard = Controller::default();
        let _ = custom.load(video(first));
        let _ = standard.load(video(second.clone()));
        Self {
            custom,
            standard,
            player: MediaPlayer::default(),
            second,
            light: false,
            bounds: Rect::new(0, 0, 0, 0),
            smoke,
            pausing: false,
            painted: 0,
        }
    }
    fn buttons(&self) -> [Button<'static>; 4] {
        let playing = self.custom.snapshot().state == State::Playing;
        [
            Button::new(
                Rect::new(8, 8, 90, 28),
                if playing { "Pause A" } else { "Play A" },
            ),
            Button::secondary(Rect::new(104, 8, 70, 28), "Audio B"),
            Button::secondary(Rect::new(180, 8, 70, 28), "Video B"),
            Button::secondary(Rect::new(256, 8, 64, 28), "Theme"),
        ]
    }
    fn smoke_step(&mut self) {
        let a = self.custom.snapshot();
        let b = self.standard.snapshot();
        if a.error.is_some() || b.error.is_some() {
            panic!("media open failure {:?} {:?}", a.error, b.error)
        }
        if b.audio.is_some() {
            assert!(b.picture.is_none());
            if b.state == State::Ready {
                self.standard.command(Command::Play).unwrap();
            } else if b.state == State::Ended {
                assert_eq!(b.position_ms, 6000);
                #[cfg(target_os = "linux")]
                println!("ALSA null WAV ended at {} ms", b.position_ms);
                self.close_requested();
            }
        } else if a.state == State::Ready && b.state == State::Ready {
            self.custom.command(Command::Play).unwrap();
            self.standard.command(Command::Play).unwrap();
        } else if a.position_ms >= 500 && !self.pausing {
            self.custom.command(Command::Pause).unwrap();
            self.light = true;
            self.pausing = true
        } else if a.state == State::Paused && b.position_ms >= 1200 && self.painted > 2 {
            #[cfg(target_os = "linux")]
            println!(
                "draws={} custom_paused_ms={} player_ms={}",
                self.painted, a.position_ms, b.position_ms
            );
            self.standard.load(audio(true)).unwrap();
        }
    }
}
impl App for Demo {
    fn view(&mut self, c: &mut Canvas, theme: &Theme) {
        let t = if self.light {
            &Theme::sunlight_light()
        } else {
            theme
        };
        let r = Rect::new(0, 0, c.width, c.height);
        c.fill_rect(r, t.bg);
        for b in self.buttons() {
            b.draw(c, t)
        }
        let wide = r.w >= 660;
        let width = if wide { r.w / 2 } else { r.w };
        let height = if wide {
            r.h.saturating_sub(44)
        } else {
            r.h.saturating_sub(44) / 2
        };
        let a = Rect::new(0, 44, width, height.saturating_sub(28));
        let s = self.custom.snapshot();
        MediaView::default().draw(c, a, r, s, None);
        c.draw_text(
            8,
            a.bottom() + 4,
            s.error.unwrap_or("A   External controls"),
            t.text,
        );
        self.bounds = Rect::new(
            if wide { width as i32 } else { 0 },
            if wide { 44 } else { 44 + height as i32 },
            width,
            height,
        );
        self.player
            .draw(c, self.bounds, t, self.standard.snapshot());
        self.painted += 1;
    }
    fn update(&mut self, e: Event) -> bool {
        let dirty = self.custom.poll() | self.standard.poll();
        if self.smoke && e == Event::Tick {
            self.smoke_step()
        }
        if let Event::Click { x, y } = e {
            if let Some(i) = self
                .buttons()
                .iter()
                .position(|b| b.rect.contains(Point::new(x, y)))
            {
                match i {
                    0 => {
                        let cmd = if self.custom.snapshot().state == State::Playing {
                            Command::Pause
                        } else {
                            Command::Play
                        };
                        let _ = self.custom.command(cmd);
                    }
                    1 => {
                        let _ = self.standard.load(audio(false));
                    }
                    2 => {
                        let _ = self.standard.load(video(self.second.clone()));
                    }
                    _ => self.light = !self.light,
                }
                return true;
            }
        }
        dirty
            | matches!(
                self.player.update(e, self.bounds, &mut self.standard),
                Ok(Response::Changed)
            )
    }
    fn poll_timeout_ms(&self) -> u64 {
        if [&self.custom, &self.standard]
            .iter()
            .any(|c| matches!(c.snapshot().state, State::Loading | State::Playing))
        {
            12
        } else {
            100
        }
    }
    fn close_requested(&mut self) -> bool {
        self.custom.close();
        self.standard.close();
        sunlight_ui::request_close();
        false
    }
}
const WINDOW: WindowConfig = WindowConfig {
    title: "Sunlight Media",
    width: 880,
    height: 400,
    decoration: WindowDecoration::Normal,
};
#[cfg(target_os = "linux")]
fn main() {
    let mut args = std::env::args().skip(1).filter(|a| a != "--smoke");
    let first = args
        .next()
        .unwrap_or_else(|| "assets/video/sunlight-scene-sample.avi".into());
    let second = args.next().unwrap_or_else(|| first.clone());
    let mut demo = Demo::new(first, second, std::env::args().any(|a| a == "--smoke"));
    sunlight_ui::wayland::run(&mut demo, WINDOW).unwrap();
}
#[cfg(target_os = "none")]
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    sunlight_ipc::ProcessExit::exit(1)
}
#[cfg(target_os = "none")]
#[no_mangle]
pub extern "C" fn _start() -> ! {
    let sample = "/usr/share/sunlightos/media/sunlight-scene-sample.avi";
    let mut demo = Demo::new(sample.into(), sample.into(), false);
    let Some(mut window) = sunlight_ui::Window::connect(WINDOW) else {
        sunlight_ipc::ProcessExit::exit(1)
    };
    window.run(&mut demo);
    drop(demo);
    drop(window);
    sunlight_ipc::ProcessExit::exit(0)
}
