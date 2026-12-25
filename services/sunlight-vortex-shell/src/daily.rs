use super::{debug_log, decode_simg};
use sunlight_wallpaper::{load_desktop_config, save_desktop_config, USER_WALLPAPER_DIR};

const LAST: &str = ".config/sunlight/bing-last";

fn enabled() -> bool {
    load_desktop_config().is_ok_and(|config| config.bing)
}

fn save(path: &str, data: &[u8]) -> bool {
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

fn fetch(path: &str, limit: usize) -> Option<Vec<u8>> {
    use sunlight_fetch::{
        backend::perform_request_filtered,
        http::{HttpRequest, ParsedUrl},
        FetchError,
    };
    if !enabled() {
        return None;
    }
    debug_log("[VORTEX] Bing request\n");
    let url = ParsedUrl::parse(&format!("https://www.bing.com{path}")).ok()?;
    let request = HttpRequest {
        method: "GET",
        path: url.path.clone(),
        host: url.host.clone(),
        headers: vec![],
        body: None,
    };
    let result = perform_request_filtered(url, request, limit, &mut |target| {
        if enabled() && target.uses_tls() && target.port == 443 && target.host == "www.bing.com" {
            Ok(())
        } else {
            Err(FetchError::BlockedByPolicy)
        }
    })
    .map_err(|error| debug_log(&format!("[VORTEX] Bing fetch failed: {error:?}\n")))
    .ok()?;
    debug_log(&format!(
        "[VORTEX] Bing HTTP {} security={:?} bytes={}\n",
        result.response.status_code,
        result.connection_security,
        result.body.len()
    ));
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
    decode_simg(&data)
        .map_err(|_| debug_log("[VORTEX] Bing invalid image\n"))
        .ok()?;
    Some(data)
}

#[derive(Default)]
pub(super) struct Daily {
    attempted: Option<u64>,
    pending: Option<std::thread::JoinHandle<Option<Vec<u8>>>>,
}

impl Daily {
    pub(super) fn poll(&mut self) {
        let day = sunlight_ipc::get_time_utc() / 86400;
        let enabled = enabled();
        if !enabled {
            self.attempted = None;
        }
        if let Some(worker) = &self.pending {
            if !worker.is_finished() {
                return;
            }
            let image = self.pending.take().unwrap().join().ok().flatten();
            if enabled && self.attempted == Some(day) {
                if image.is_some_and(|bytes| apply(&bytes)) {
                    let _ = sunlight_wallpaper::save_preference(LAST, &day.to_le_bytes());
                    debug_log("[VORTEX] Bing applied\n");
                } else {
                    debug_log("[VORTEX] Bing update failed\n");
                }
            }
        }
        if day != 0
            && enabled
            && self.attempted != Some(day)
            && sunlight_wallpaper::preference(LAST)
                .is_ok_and(|last| last.as_deref() != Some(&day.to_le_bytes()))
        {
            self.attempted = Some(day);
            self.pending = std::thread::Builder::new()
                .stack_size(512 * 1024)
                .spawn(download)
                .ok();
        }
    }
}

fn apply(data: &[u8]) -> bool {
    let Ok(mut config) = load_desktop_config() else {
        return false;
    };
    if !config.bing {
        return false;
    }
    let Ok(directory) = sunlight_wallpaper::user_path(USER_WALLPAPER_DIR) else {
        return false;
    };
    let slot = if config.wallpaper.ends_with("/Bing-A.jpg") {
        "B"
    } else {
        "A"
    };
    let path = format!("{directory}/Bing-{slot}.jpg");
    if sunlight_libc::mkdir_recursive(directory.as_bytes()).is_err()
        || !save(&path, data)
        || !enabled()
        || load_desktop_config().as_ref() != Ok(&config)
    {
        return false;
    }
    config.wallpaper = path;
    save_desktop_config(&config).is_ok()
}
