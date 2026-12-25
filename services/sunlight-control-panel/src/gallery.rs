use super::*;
use std::thread::{Builder, JoinHandle};
use sunlight_ipc::ThumbMsg;
use sunlight_wallpaper::{read_file_bytes, USER_WALLPAPER_DIR};

pub fn save(path: &str, data: &[u8]) -> bool {
    use sunlight_libc as libc;
    let tmp = format!("{path}.tmp");
    let Ok(fd) = libc::open_with_flags(
        tmp.as_bytes(),
        libc::O_CREAT | libc::O_TRUNC | libc::O_WRONLY,
    ) else {
        return false;
    };
    let written = libc::write_all(fd, data).is_ok();
    let closed = libc::close(fd).is_ok();
    written && closed && libc::rename(tmp.as_bytes(), path.as_bytes()).is_ok()
}
fn thumbnail(path: String) -> Option<RgbaImage> {
    let bytes = path.as_bytes();
    let mut hash = 0xcbf29ce484222325u64;
    for byte in bytes.iter().chain(&[0; 4]) {
        hash = (hash ^ u64::from(*byte)).wrapping_mul(0x100000001b3);
    }
    let cache = format!("/root/.cache/sunlightos/thumbs/normal/{hash:016x}.simg");
    let cached = || {
        decode_simg(&read_file_bytes(cache.as_bytes(), 128 * 1024)?)
            .ok()
            .filter(|image| image.width <= 128 && image.height <= 128)
    };
    if let Some(image) = cached() {
        return Some(image);
    }
    if let Some(endpoint) = nameserver_lookup_timeout("thumbd", 25) {
        let mut rest = bytes;
        loop {
            let last = rest.len() <= 24;
            let mut payload = [0u8; 32];
            let size = rest.len().min(32);
            payload[..size].copy_from_slice(&rest[..size]);
            let mut message = IpcMsg::with_label(if last {
                ThumbMsg::PATH_END
            } else {
                ThumbMsg::PATH_CHUNK
            });
            for (index, word) in payload.chunks_exact(8).enumerate() {
                message.words[index] = u64::from_le_bytes(word.try_into().unwrap());
            }
            if last {
                message.words[3] = bytes.len() as u64;
            }
            if ipc_call_timeout(endpoint, message, 500).is_err() {
                break;
            }
            if last {
                if let Some(image) = cached() {
                    return Some(image);
                }
                break;
            }
            rest = &rest[size..];
        }
    }
    let source = read_preview_wallpaper_bytes(bytes)?;
    let image = decode_simg(&source).ok()?;
    Some(sunlight_ui::image::scale_fit(&image, 144, 90))
}
const DAILY: &str = "/root/.config/sunlight/bing-daily";
fn fetch(path: &str, limit: usize) -> Option<Vec<u8>> {
    use sunlight_fetch::{
        backend::perform_request_filtered,
        http::{HttpRequest, ParsedUrl},
        FetchError,
    };
    let url = ParsedUrl::parse(&format!("https://www.bing.com{path}")).ok()?;
    let request = HttpRequest {
        method: "GET",
        path: url.path.clone(),
        host: url.host.clone(),
        headers: vec![],
        body: None,
    };
    let result = perform_request_filtered(url, request, limit, &mut |target| {
        if target.uses_tls() && target.port == 443 && target.host == "www.bing.com" {
            Ok(())
        } else {
            Err(FetchError::BlockedByPolicy)
        }
    })
    .ok()?;
    (result.response.status_code == 200
        && result.connection_security == sunlight_cert::ConnectionSecurity::Secure)
        .then_some(result.body)
}
fn download() -> Option<Vec<u8>> {
    let _deadline = sunlight_fetch::ipc::NativeDeadline::new(25000).ok()?;
    let metadata = fetch("/HPImageArchive.aspx?format=js&idx=0&n=1&mkt=en-US", 32768)?;
    let raw = core::str::from_utf8(&metadata)
        .ok()?
        .split_once("\"url\":\"")?
        .1
        .split('"')
        .next()?;
    let name = raw.strip_prefix("/th?id=OHR.")?.split_once("_1920x1080")?.0;
    if name.len() > 120
        || name.is_empty()
        || !name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"._-".contains(&byte))
    {
        return None;
    }
    let data = fetch(&format!("/th?id=OHR.{name}_1280x720.jpg"), 1500000)?;
    if !data.starts_with(&[255, 216])
        || sunlight_ui::image::inspect_image_dimensions(&data).ok()? != (1280, 720)
    {
        return None;
    }
    decode_simg(&data).ok()?;
    Some(data)
}
#[derive(Default)]
pub struct Gallery {
    pub tiles: Vec<Option<RgbaImage>>,
    worker: Option<JoinHandle<Option<RgbaImage>>>,
    next: usize,
    pub daily: bool,
    attempt: u64,
    download: Option<JoinHandle<Option<Vec<u8>>>>,
}
impl Gallery {
    pub fn new() -> Self {
        let record = read_file_bytes(DAILY.as_bytes(), 16);
        let day = record.and_then(|data| Some(u64::from_le_bytes(data.try_into().ok()?)));
        Self {
            daily: day.is_some(),
            attempt: day.unwrap_or(0),
            ..Default::default()
        }
    }
    pub fn reset(&mut self) {
        self.tiles.clear();
        self.next = 0;
        self.worker = None;
    }
}
impl ControlPanelApp {
    pub fn toggle_daily(&mut self) {
        let _ = sunlight_libc::mkdir_recursive(b"/root/.config/sunlight");
        let ok = if self.gallery.daily {
            sunlight_libc::unlink(DAILY.as_bytes()).is_ok()
        } else {
            save(DAILY, &0u64.to_le_bytes())
        };
        if ok {
            self.gallery.daily = !self.gallery.daily;
            self.gallery.attempt = 0;
            self.gallery.download = None;
            self.wallpaper_status_len = 0;
        } else {
            self.set_wallpaper_status("Could not save daily preference");
        }
    }
    pub fn gallery_tick(&mut self) -> bool {
        let day = sunlight_ipc::get_time_utc() / 86400;
        let state = &mut self.gallery;
        if state.daily && state.attempt != day && state.download.is_none() {
            state.attempt = day;
            state.download = Builder::new().stack_size(512 * 1024).spawn(download).ok();
            if state.download.is_none() {
                self.set_wallpaper_status("Daily update unavailable");
                return true;
            }
        }
        if state.download.as_ref().is_some_and(JoinHandle::is_finished) {
            let image = state.download.take().unwrap().join().ok().flatten();
            let mut config = load_desktop_config();
            let slot = if config.wallpaper.ends_with("/Bing-A.jpg") {
                "B"
            } else {
                "A"
            };
            let path = format!("{USER_WALLPAPER_DIR}/Bing-{slot}.jpg");
            if let Some(data) = image {
                if sunlight_libc::mkdir_recursive(USER_WALLPAPER_DIR.as_bytes()).is_ok()
                    && save(&path, &data)
                {
                    config.wallpaper = path;
                    if save_desktop_config(&config).is_ok() {
                        save(DAILY, &day.to_le_bytes());
                        self.wallpaper_config = config;
                        self.wallpaper_items.clear();
                        self.refresh_wallpaper_list();
                        self.set_wallpaper_status("Daily image applied");
                        return true;
                    }
                }
            }
            self.set_wallpaper_status("Daily update failed. Wallpaper unchanged.");
            return true;
        }
        if self.page != Page::Wallpaper {
            return false;
        }
        if state.worker.as_ref().is_some_and(JoinHandle::is_finished) {
            state
                .tiles
                .push(state.worker.take().unwrap().join().ok().flatten());
            return true;
        }
        if state.worker.is_none() && state.next < self.wallpaper_items.len().min(48) {
            let path = self.wallpaper_items[state.next].preview_path.clone();
            state.next += 1;
            state.worker = Builder::new()
                .stack_size(512 * 1024)
                .spawn(move || thumbnail(path))
                .ok();
            if state.worker.is_none() {
                state.tiles.push(None);
                return true;
            }
        }
        false
    }
}
