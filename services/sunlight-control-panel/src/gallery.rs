use super::*;
use std::thread::{Builder, JoinHandle};
use sunlight_ipc::ThumbMsg;
use sunlight_wallpaper::read_file_bytes;

fn thumbnail(path: String) -> Option<RgbaImage> {
    let bytes = path.as_bytes();
    let mut hash = 0xcbf29ce484222325u64;
    for byte in bytes.iter().chain(&[0; 4]) {
        hash = (hash ^ u64::from(*byte)).wrapping_mul(0x100000001b3);
    }
    let cache =
        sunlight_wallpaper::user_path(&format!(".cache/sunlightos/thumbs/normal/{hash:016x}.simg"))
            .ok()?;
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
            if !matches!(ipc_call_timeout(endpoint, message, 500),Ok(reply) if reply.label==ThumbMsg::REPLY)
            {
                debug_log("[SETTINGS] thumbd request failed\n");
                break;
            }
            if last {
                if let Some(image) = cached() {
                    debug_log("[SETTINGS] thumbd replied, cache decoded\n");
                    return Some(image);
                }
                debug_log("[SETTINGS] thumbd replied without usable cache\n");
                break;
            }
            rest = &rest[size..];
        }
    } else {
        debug_log("[SETTINGS] thumbd unavailable\n");
    }
    let source = read_preview_wallpaper_bytes(bytes)?;
    let image = decode_simg(&source).ok()?;
    Some(sunlight_ui::image::scale_fit(&image, 144, 90))
}
#[derive(Default)]
pub struct Gallery {
    pub tiles: Vec<Option<RgbaImage>>,
    worker: Option<JoinHandle<Option<RgbaImage>>>,
    next: usize,
    pub daily: bool,
}
impl Gallery {
    pub fn reset(&mut self) {
        self.tiles.clear();
        self.next = 0;
        self.worker = None;
    }
}
impl ControlPanelApp {
    pub fn toggle_daily(&mut self) {
        let mut config = match load_desktop_config() {
            Ok(config) => config,
            Err(_) => {
                self.set_wallpaper_status("Cannot read wallpaper settings");
                return;
            }
        };
        config.bing = !self.gallery.daily;
        if save_desktop_config(&config).is_ok() {
            self.gallery.daily = config.bing;
            self.saved_wallpaper.bing = config.bing;
            self.wallpaper_config.bing = config.bing;
            self.set_wallpaper_status(if self.gallery.daily {
                "Daily updates enabled and saved"
            } else {
                "Daily updates disabled and saved"
            });
        } else {
            self.set_wallpaper_status("Could not save daily preference");
        }
    }
    pub fn gallery_tick(&mut self) -> bool {
        let state = &mut self.gallery;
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
