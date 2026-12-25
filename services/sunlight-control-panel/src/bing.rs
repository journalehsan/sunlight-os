use super::*;
use std::sync::{
    atomic::{AtomicU64, Ordering},
    Arc,
};
use sunlight_fetch::{http::HttpRequest, ipc, FetchError};
use sunlight_libc as libc;
use sunlight_wallpaper::{
    preference, read_file_bytes, save_preference, user_path, USER_WALLPAPER_DIR,
};

const INDEX: &str = ".config/sunlight/bing-gallery.json";
const CACHE: &str = ".cache/sunlightos/bing";
const LIMIT: usize = 1_500_000;
pub type Result<T> = std::result::Result<T, &'static str>;
const STORAGE: &str = "Check cache permissions and free space";
const INVALID: &str = "Invalid Bing image. Try again later";
const HTTP: &str = "Bing request failed. Check your connection";

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Action {
    Restore,
    Download,
    Add,
    Keep,
}
#[derive(Default, Clone, Debug, PartialEq)]
pub struct Library {
    ready: Option<String>,
    slot: Option<String>,
    kept: bool,
}
#[derive(Default)]
pub struct Bing {
    pub library: Library,
    pub pending: Option<Action>,
    pub running: Option<Action>,
    pub progress: Arc<AtomicU64>,
    error: Option<(Action, &'static str)>,
    focus: usize,
}

fn valid_id(id: &str) -> bool {
    (1..=120).contains(&id.len())
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"._-".contains(&byte))
}
fn identity(metadata: &[u8]) -> Result<String> {
    let data: serde_json::Value = serde_json::from_slice(metadata).map_err(|_| INVALID)?;
    let image = &data["images"][0];
    let id = image["urlbase"]
        .as_str()
        .and_then(|url| url.strip_prefix("/th?id=OHR."))
        .or_else(|| {
            image["url"]
                .as_str()?
                .strip_prefix("/th?id=OHR.")?
                .split_once("_1920x1080")
                .map(|pair| pair.0)
        })
        .filter(|id| valid_id(id))
        .ok_or(INVALID)?;
    Ok(id.into())
}
fn transport(error: FetchError) -> &'static str {
    let (stage, message) = match &error {
        FetchError::IpcError(reason) if reason.contains("service unavailable") => {
            ("service lookup", "Network service unavailable. Retry later")
        }
        FetchError::CapabilityDenied { .. } => {
            ("service lookup", "Network access unavailable. Retry later")
        }
        FetchError::DnsResolutionFailed(_) => ("DNS", "Cannot resolve Bing. Check DNS"),
        FetchError::TlsHandshakeFailed(_)
        | FetchError::TlsCertInvalid(_)
        | FetchError::TlsCertExpired => ("TLS", "TLS failed. Check time and certificates"),
        _ => ("HTTP", HTTP),
    };
    debug_log(&format!("[SETTINGS] Bing stage={stage} error={error:?}\n"));
    message
}
fn fetch(path: String, limit: usize, progress: Option<&AtomicU64>) -> Result<Vec<u8>> {
    let host = "www.bing.com";
    let request = HttpRequest {
        method: "GET",
        host: host.into(),
        path,
        headers: vec![],
        body: None,
    };
    let addr = ipc::dns_resolve(host).map_err(transport)?;
    let (response, mut handle, initial) =
        ipc::http_request(host, &addr, 443, true, &request).map_err(transport)?;
    if handle.connection_security() != sunlight_cert::ConnectionSecurity::Secure {
        return Err(transport(FetchError::TlsHandshakeFailed(
            "unverified session".into(),
        )));
    }
    if response.status_code != 200 {
        return Err(transport(FetchError::HttpError {
            status: response.status_code,
            message: response.status_text,
        }));
    }
    ipc::read_body_limited_with_progress(
        &mut handle,
        "GET",
        &response,
        &initial,
        limit,
        |received, total| {
            if let Some(counter) = progress {
                counter.store(
                    ((total.unwrap_or(0).min(limit) as u64) << 32) | received.min(limit) as u64,
                    Ordering::Relaxed,
                );
            }
        },
    )
    .map_err(transport)
}

fn valid(bytes: &[u8]) -> bool {
    bytes.len() <= LIMIT
        && bytes.starts_with(&[255, 216])
        && bytes.ends_with(&[255, 217])
        && sunlight_ui::image::inspect_image_dimensions(bytes) == Ok((1280, 720))
        && decode_simg(bytes).is_ok()
}
fn cached(path: &str) -> Option<Vec<u8>> {
    read_file_bytes(path.as_bytes(), LIMIT + 1).filter(|bytes| valid(bytes))
}
fn publish(path: &str, bytes: &[u8]) -> Result<()> {
    let dir = path.rsplit_once('/').ok_or(STORAGE)?.0;
    libc::mkdir_recursive(dir.as_bytes()).map_err(|_| STORAGE)?;
    let temp = format!("{dir}/.bing-{}.tmp", libc::getpid());
    let fd = libc::open_with_flags_mode(
        temp.as_bytes(),
        libc::O_WRONLY | libc::O_CREAT | libc::O_EXCL,
        0o600,
    )
    .map_err(|_| STORAGE)?;
    let written = libc::write_all(fd, bytes);
    let closed = libc::close(fd);
    if written.is_err()
        || closed.is_err()
        || libc::rename_no_replace(temp.as_bytes(), path.as_bytes()).is_err()
    {
        let _ = libc::unlink(temp.as_bytes());
        return Err(STORAGE);
    }
    Ok(())
}

fn cache_path(dir: &str, id: &str) -> String {
    format!("{dir}/{id}.jpg")
}
fn personal_path(dir: &str, id: &str) -> String {
    format!("{dir}/Bing-{id}.jpg")
}

impl Library {
    fn load() -> Result<Self> {
        let Some(bytes) = preference(INDEX).map_err(|_| STORAGE)? else {
            return Ok(Self::default());
        };
        Self::decode(&bytes)
    }
    pub(super) fn decode(bytes: &[u8]) -> Result<Self> {
        let (ready, slot): (Option<String>, Option<String>) =
            serde_json::from_slice(bytes).map_err(|_| STORAGE)?;
        if !ready.iter().chain(&slot).all(|id| valid_id(id)) {
            return Err(STORAGE);
        }
        Ok(Self {
            ready,
            slot,
            kept: false,
        })
    }
    fn encode(&self) -> Result<Vec<u8>> {
        serde_json::to_vec(&(&self.ready, &self.slot)).map_err(|_| STORAGE)
    }
    fn save(&self) -> Result<()> {
        let bytes = self.encode()?;
        save_preference(INDEX, &bytes).map_err(|_| STORAGE)
    }
    fn protects(&self, dir: &str, id: &str, active: &str) -> bool {
        self.slot.as_deref() == Some(id)
            || self.ready.as_deref() == Some(id)
            || cache_path(dir, id) == active
    }
    fn prune(&self, dir: &str, active: &str, incoming: &str) -> Result<()> {
        libc::mkdir_recursive(dir.as_bytes()).map_err(|_| STORAGE)?;
        let entries = libc::file_ops::read_directory(dir, 16).map_err(|_| STORAGE)?;
        for entry in &entries {
            let Ok(name) = core::str::from_utf8(entry.name_bytes()) else {
                continue;
            };
            if let Some(id) = name.strip_suffix(".jpg").filter(|id| valid_id(id)) {
                if id != incoming && !self.protects(dir, id, active) {
                    libc::unlink(cache_path(dir, id).as_bytes()).map_err(|_| STORAGE)?;
                }
            }
        }
        Ok(())
    }
    fn prepare(
        &mut self,
        id: String,
        exists: bool,
        download: impl FnOnce() -> Result<()>,
    ) -> Result<()> {
        if !exists {
            download()?;
        }
        self.ready = Some(id);
        Ok(())
    }
    fn add(&mut self) -> Result<()> {
        self.slot = Some(self.ready.clone().ok_or(INVALID)?);
        Ok(())
    }
}

pub fn execute(action: Action, progress: &AtomicU64) -> Result<Library> {
    let mut library = Library::load()?;
    let dir = user_path(CACHE).map_err(|_| STORAGE)?;
    let personal = user_path(USER_WALLPAPER_DIR).map_err(|_| STORAGE)?;
    match action {
        Action::Restore | Action::Add => {
            if library
                .ready
                .as_ref()
                .is_some_and(|id| cached(&cache_path(&dir, id)).is_none())
            {
                library.ready = None;
            }
            if library.ready.is_none() {
                library.ready = library
                    .slot
                    .clone()
                    .filter(|id| cached(&cache_path(&dir, id)).is_some());
            }
            if action == Action::Add {
                library.add()?;
                library.save()?;
            }
        }
        Action::Download => {
            let _deadline = ipc::NativeDeadline::new(25000).map_err(transport)?;
            let metadata = fetch(
                "/HPImageArchive.aspx?format=js&idx=0&n=1&mkt=en-US".into(),
                32768,
                None,
            )?;
            let id = identity(&metadata)?;
            let path = cache_path(&dir, &id);
            let active = load_desktop_config().map_err(|_| STORAGE)?.wallpaper;
            let exists = cached(&path).is_some();
            if !exists && libc::stat(path.as_bytes()).is_ok() {
                if library.protects(&dir, &id, &active) {
                    return Err(INVALID);
                }
                libc::unlink(path.as_bytes()).map_err(|_| STORAGE)?;
            }
            library.prune(&dir, &active, &id)?;
            library.prepare(id.clone(), exists, || {
                let bytes = match cached(&personal_path(&personal, &id)) {
                    Some(bytes) => bytes,
                    None => fetch(
                        format!("/th?id=OHR.{id}_1280x720.jpg"),
                        LIMIT,
                        Some(progress),
                    )?,
                };
                if !valid(&bytes) {
                    return Err(INVALID);
                }
                publish(&path, &bytes)
            })?;
            library.save()?;
        }
        Action::Keep => {
            let id = library.slot.as_ref().ok_or(INVALID)?;
            let bytes = cached(&cache_path(&dir, id)).ok_or(INVALID)?;
            let path = personal_path(&personal, id);
            if cached(&path).is_none() {
                publish(&path, &bytes)?;
            }
        }
    }
    library.kept = library
        .slot
        .as_ref()
        .is_some_and(|id| libc::stat(personal_path(&personal, id).as_bytes()).is_ok());
    Ok(library)
}

pub fn list(active: &str) -> Vec<WallpaperEntry> {
    let mut items = scan_wallpapers(active);
    if let Ok(dir) = user_path(CACHE) {
        let slot = Library::load()
            .ok()
            .and_then(|library| library.slot)
            .map(|id| cache_path(&dir, &id));
        use sunlight_wallpaper::WallpaperSource;
        for (path, label, source) in [
            (slot, "Bing daily image", WallpaperSource::Bing),
            (
                active
                    .starts_with(&format!("{dir}/"))
                    .then(|| active.to_string()),
                "Current wallpaper",
                WallpaperSource::User,
            ),
        ] {
            if let Some(path) =
                path.filter(|path| !items.iter().any(|item| &item.apply_path == path))
            {
                items.push(WallpaperEntry {
                    selected: path == active,
                    label: label.into(),
                    source,
                    preview_path: path.clone(),
                    apply_path: path.clone(),
                    thumbnail_path: None,
                    path,
                });
            }
        }
    }
    items
}

impl Bing {
    fn buttons(&self) -> Vec<(Action, &'static str)> {
        let mut actions = Vec::new();
        if let Some((failed, _)) = self.error {
            actions.push((failed, "Retry"));
        }
        if self.library.ready.is_some() && !actions.iter().any(|entry| entry.0 == Action::Add) {
            actions.push((Action::Add, "Add to wallpapers"));
        }
        if self.error.is_none() {
            actions.push((
                Action::Download,
                if self.library.ready.is_some() {
                    "Refresh"
                } else {
                    "Download"
                },
            ));
        }
        if self.library.slot.is_some()
            && self.library.slot == self.library.ready
            && !self.library.kept
            && self.error.is_none()
        {
            actions.push((Action::Keep, "Keep in My Wallpapers"));
        }
        actions
    }
    fn queue(&mut self, action: Action) {
        if self.pending.is_none() && self.running.is_none() {
            self.progress.store(0, Ordering::Relaxed);
            self.pending = Some(action);
            self.focus = 0;
            self.error = None;
        }
    }
    pub fn finish(&mut self, action: Action, result: Result<Library>) -> bool {
        self.running = None;
        match result {
            Ok(library) => {
                self.library = library;
                self.error = None;
                true
            }
            Err(message) => {
                if message == INVALID || message == STORAGE {
                    let stage = if message == INVALID {
                        "validation"
                    } else {
                        "cache write"
                    };
                    debug_log(&format!(
                        "[SETTINGS] Bing stage={stage} action={action:?}\n"
                    ));
                }
                self.error = Some((action, message));
                false
            }
        }
    }
}
impl ControlPanelApp {
    fn bing_button(&self, index: usize) -> Rect {
        let width = self.win_w() - 52;
        if width >= 490 {
            let sizes: Vec<u32> = self
                .gallery
                .bing
                .buttons()
                .iter()
                .map(|(_, label)| match *label {
                    "Keep in My Wallpapers" => 200,
                    "Add to wallpapers" => 158,
                    _ => 112,
                })
                .collect();
            let offset: u32 = sizes[..index].iter().sum();
            Rect::new(
                26 + offset as i32 + index as i32 * 6,
                self.bing_y() + 68,
                sizes[index],
                32,
            )
        } else {
            Rect::new(26, self.bing_y() + 64 + index as i32 * 36, width, 32)
        }
    }
    pub fn bing_click(&mut self, point: Point) {
        for (index, (action, _)) in self.gallery.bing.buttons().into_iter().enumerate() {
            if self.bing_button(index).contains(point) {
                self.gallery.bing.queue(action);
                return;
            }
        }
    }
    pub fn bing_tab(&mut self) {
        let focused = self.bing_focused();
        self.nav.focus = navigation::BING;
        self.nav.scroll = (self.bing_y() as u32).saturating_sub(20);
        let bing = &mut self.gallery.bing;
        bing.focus = if focused {
            (bing.focus + 1) % bing.buttons().len()
        } else {
            0
        };
    }
    pub fn bing_activate(&mut self) {
        let bing = &mut self.gallery.bing;
        if let Some(&(action, _)) = bing.buttons().get(bing.focus) {
            bing.queue(action);
        }
    }
    pub fn draw_bing(&self, canvas: &mut Canvas, theme: &Theme) {
        let bing = &self.gallery.bing;
        let rect = self.bing_rect();
        canvas.fill_rounded_rect(rect, 10, theme.panel);
        let top = rect.y;
        Self::draw_label(
            canvas,
            Rect::new(26, top + 6, rect.w - 20, 24),
            "Bing daily image",
            theme,
            FontRole::UiMedium,
        );
        let busy = bing.running.or(bing.pending);
        let status = match busy {
            Some(Action::Download) => {
                let value = bing.progress.load(Ordering::Relaxed);
                let total = value >> 32;
                if total > 0 {
                    format!("Downloading {} / {total} bytes", value as u32)
                } else {
                    format!(
                        "Downloading{}",
                        ".".repeat((monotonic_millis() / 300 % 3 + 1) as usize)
                    )
                }
            }
            Some(_) => "Checking local image…".into(),
            None if bing.error.is_some() => bing.error.unwrap().1.into(),
            None if bing.library.ready.is_some() => {
                canvas.fill_rounded_rect(Rect::new(27, top + 39, 10, 10), 5, theme.ok);
                if bing.library.kept && bing.library.ready == bing.library.slot {
                    "Ready · Kept in My Wallpapers".into()
                } else {
                    "Ready to add".into()
                }
            }
            None => "Download only when you choose.".into(),
        };
        Self::draw_dim_label(
            canvas,
            Rect::new(44, top + 31, rect.w - 40, 24),
            &status,
            theme,
            FontRole::UiSmall,
        );
        if busy.is_none() {
            for (index, (_, label)) in bing.buttons().into_iter().enumerate() {
                let button = self.bing_button(index);
                Self::draw_button(canvas, theme, Button::secondary(button, label));
                if self.bing_focused() && bing.focus == index {
                    canvas.stroke_rounded_rect(button, 6, 2, theme.accent);
                }
            }
        }
        Self::draw_label(
            canvas,
            Rect::new(20, rect.bottom() + 3, rect.w, 24),
            self.wallpaper_status_str(),
            theme,
            FontRole::UiRegular,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn provider_key_ignores_request_parameters_and_rejects_paths() {
        let key =
            identity(br#"{"images":[{"url":"/th?id=OHR.Lake_EN-US123_1920x1080.jpg&pid=abc"}]}"#)
                .unwrap();
        assert_eq!(
            key,
            identity(br#"{"images":[{"urlbase":"/th?id=OHR.Lake_EN-US123"}]}"#).unwrap()
        );
        assert!(identity(br#"{"images":[{"urlbase":"/th?id=OHR../outside"}]}"#).is_err());
    }
    #[test]
    fn cache_hit_skips_image_and_failed_refresh_preserves_offline_add() {
        let mut library = Library::default();
        library
            .prepare("Lake".into(), true, || panic!("duplicate image request"))
            .unwrap();
        assert!(library
            .prepare("Sea".into(), false, || Err(STORAGE))
            .is_err());
        let mut restored = Library::decode(&library.encode().unwrap()).unwrap();
        assert_eq!(restored.ready.as_deref(), Some("Lake"));
        assert_eq!(restored.slot, None);
        restored.add().unwrap();
        assert_eq!(restored.slot, restored.ready);
    }
    #[test]
    fn replacement_preserves_active_and_kept_paths() {
        let mut library = Library::default();
        library.prepare("A".into(), false, || Ok(())).unwrap();
        library.add().unwrap();
        let active = cache_path("/cache", "A");
        let pin = personal_path("/pictures", "A");
        library.prepare("B".into(), false, || Ok(())).unwrap();
        assert_eq!(library.slot.as_deref(), Some("A"));
        library.add().unwrap();
        let restored = Library::decode(&library.encode().unwrap()).unwrap();
        assert_eq!(restored.slot.as_deref(), Some("B"));
        assert!(restored.protects("/cache", "A", &active));
        assert!(restored.protects("/cache", "B", &active));
        assert!(!restored.protects("/cache", "C", &active));
        assert!(!pin.starts_with("/cache/"));
    }
    #[test]
    fn overlapping_downloads_coalesce_and_failure_offers_retry_and_add() {
        let mut bing = Bing::default();
        bing.library.ready = Some("Lake".into());
        bing.queue(Action::Download);
        bing.running = bing.pending.take();
        bing.queue(Action::Download);
        assert!(bing.pending.is_none());
        bing.finish(Action::Download, Err(HTTP));
        assert_eq!(
            bing.buttons(),
            [
                (Action::Download, "Retry"),
                (Action::Add, "Add to wallpapers")
            ]
        );
    }
}
