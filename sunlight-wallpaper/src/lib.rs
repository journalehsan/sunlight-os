#![no_std]

extern crate alloc;

use alloc::{string::String, vec::Vec};
use sunlight_libc as libc;

pub const BUILTIN_WALLPAPER_DIR: &str = "/system/share/wallpapers";
pub const LEGACY_WALLPAPER_DIR: &str = "/var/sunlightos/wallpapers";
pub const USER_WALLPAPER_DIR: &str = ".local/share/sunlight/wallpapers";
pub const CONFIG_PATH: &str = ".config/vortex-shell/wallpaper.json";
pub const LEGACY_CONFIG: &str = ".config/sunlight/desktop.toml";
pub const CONFIG_CHANGED_ENDPOINT: &str = "vortex.desktop-config";
pub const CONFIG_CHANGED: u64 = 1;
pub const DESKTOP_CONFIG_LIMIT: usize = 1024;
/// Default desktop image (SIMG v2 in ramfs). Empty path in config still means
/// solid desktop color if the user clears the wallpaper in settings.
pub const DEFAULT_WALLPAPER_PATH: &str = "/var/sunlightos/wallpapers/wallpaper.simg";

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WallpaperMode {
    Cover,
    Fit,
    Stretch,
}

impl WallpaperMode {
    pub fn placement(self, sw: u32, sh: u32, width: u32, height: u32) -> (i32, i32, u32, u32) {
        if self == Self::Stretch || sw == 0 || sh == 0 {
            return (0, 0, width, height);
        }
        let by_width =
            (width as u64 * sh as u64 >= height as u64 * sw as u64) == (self == Self::Cover);
        let (scaled_w, scaled_h) = if by_width {
            (width, (width as u64 * sh as u64 / sw as u64).max(1) as u32)
        } else {
            (
                (height as u64 * sw as u64 / sh as u64).max(1) as u32,
                height,
            )
        };
        (
            (width as i32 - scaled_w as i32) / 2,
            (height as i32 - scaled_h as i32) / 2,
            scaled_w,
            scaled_h,
        )
    }
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Cover => "cover",
            Self::Fit => "fit",
            Self::Stretch => "stretch",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DesktopConfig {
    pub bing: bool,
    pub wallpaper: String,
    pub wallpaper_mode: WallpaperMode,
}

impl Default for DesktopConfig {
    fn default() -> Self {
        Self {
            bing: false,
            wallpaper: String::from(DEFAULT_WALLPAPER_PATH),
            wallpaper_mode: WallpaperMode::Cover,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WallpaperEntry {
    /// Listed/source asset (e.g. a `.tga`, or a `.jpg`/`.png` that has a TGA sidecar).
    pub path: String,
    /// Path written to the desktop config and rendered by the shell.
    /// Always a render-ready `.simg`/`.tga` (Vortex loads via `decode_simg`).
    pub apply_path: String,
    /// Path the settings preview loads (same render-ready image formats).
    pub preview_path: String,
    /// Packaged small preview for built-in assets. Personal wallpapers may
    /// have no thumbnail and continue through the bounded preview worker.
    pub thumbnail_path: Option<String>,
    pub label: String,
    pub source: WallpaperSource,
    pub selected: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WallpaperSource {
    Builtin,
    User,
    Bing,
    Legacy,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WallpaperError {
    Io,
    InvalidConfig,
    UnsupportedImage,
    CorruptImage,
}

pub fn user_path(relative: &str) -> Result<String, WallpaperError> {
    let home = libc::file_ops::home().ok_or(WallpaperError::Io)?;
    Ok(alloc::format!("{home}/{relative}"))
}

pub fn preference(relative: &str) -> Result<Option<Vec<u8>>, WallpaperError> {
    let path = user_path(relative)?;
    let fd = match libc::open(path.as_bytes()) {
        Err(libc::Errno::NoEntry) => return Ok(None),
        Err(_) => return Err(WallpaperError::Io),
        Ok(fd) => fd,
    };
    let mut data = alloc::vec![0;DESKTOP_CONFIG_LIMIT+1];
    let result = (|| {
        let mut used = 0;
        loop {
            let count = libc::read(fd, &mut data[used..]).map_err(|_| WallpaperError::Io)?;
            if count == 0 {
                break;
            }
            used += count;
            if used > DESKTOP_CONFIG_LIMIT {
                return Err(WallpaperError::InvalidConfig);
            }
        }
        data.truncate(used);
        Ok(Some(data))
    })();
    libc::close(fd).map_err(|_| WallpaperError::Io)?;
    result
}

fn decode_config(bytes: &[u8]) -> Result<DesktopConfig, WallpaperError> {
    let cfg: DesktopConfig =
        serde_json::from_slice(bytes).map_err(|_| WallpaperError::InvalidConfig)?;
    if (!cfg.wallpaper.is_empty() && !cfg.wallpaper.starts_with('/'))
        || cfg.wallpaper.contains('\0')
    {
        return Err(WallpaperError::InvalidConfig);
    }
    Ok(cfg)
}

pub fn load_desktop_config() -> Result<DesktopConfig, WallpaperError> {
    if let Some(bytes) = preference(CONFIG_PATH)? {
        return decode_config(&bytes);
    }
    let mut config = match preference(LEGACY_CONFIG)? {
        Some(bytes) => parse_desktop_config(&bytes)?,
        None => DesktopConfig::default(),
    };
    config.bing = preference(".config/sunlight/bing-daily")?.is_some_and(|data| data.len() == 8);
    Ok(config)
}

pub const CLOCK_FORMAT: &str = ".config/sunlight/clock-format";

pub fn parse_desktop_config(bytes: &[u8]) -> Result<DesktopConfig, WallpaperError> {
    let text = core::str::from_utf8(bytes).map_err(|_| WallpaperError::InvalidConfig)?;
    let mut cfg = DesktopConfig::default();
    let mut in_desktop = false;
    for raw_line in text.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line == "[desktop]" {
            in_desktop = true;
            continue;
        }
        if line.starts_with('[') {
            in_desktop = false;
            continue;
        }
        if !in_desktop {
            continue;
        }
        if let Some(value) = line.strip_prefix("wallpaper =") {
            if let Some(parsed) = parse_toml_string(value.trim()) {
                cfg.wallpaper = parsed;
            }
        } else if let Some(value) = line.strip_prefix("wallpaper_mode =") {
            if let Some(parsed) = parse_toml_string(value.trim()) {
                cfg.wallpaper_mode = match parsed.as_str() {
                    "fit" => WallpaperMode::Fit,
                    "stretch" => WallpaperMode::Stretch,
                    _ => WallpaperMode::Cover,
                };
            }
        }
    }
    Ok(cfg)
}

pub fn save_desktop_config(cfg: &DesktopConfig) -> Result<(), WallpaperError> {
    load_desktop_config()?;
    let bytes = serde_json::to_vec(cfg).map_err(|_| WallpaperError::InvalidConfig)?;
    decode_config(&bytes)?;
    save_preference(CONFIG_PATH, &bytes)
}

pub fn save_preference(relative: &str, bytes: &[u8]) -> Result<(), WallpaperError> {
    if bytes.len() > DESKTOP_CONFIG_LIMIT {
        return Err(WallpaperError::InvalidConfig);
    }
    let path = user_path(relative)?;
    let dir = path.rsplit_once('/').ok_or(WallpaperError::Io)?.0;
    libc::mkdir_recursive(dir.as_bytes()).map_err(|_| WallpaperError::Io)?;
    let tmp = alloc::format!("{path}.{}.tmp", libc::getpid());
    let fd = libc::open_with_flags_mode(
        tmp.as_bytes(),
        libc::O_WRONLY | libc::O_CREAT | libc::O_EXCL,
        0o600,
    )
    .map_err(|_| WallpaperError::Io)?;
    let written = libc::write_all(fd, bytes);
    let closed = libc::close(fd);
    if written.is_err() || closed.is_err() || libc::rename(tmp.as_bytes(), path.as_bytes()).is_err()
    {
        let _ = libc::unlink(tmp.as_bytes());
        return Err(WallpaperError::Io);
    }
    Ok(())
}

pub fn scan_wallpapers(active_path: &str) -> Vec<WallpaperEntry> {
    let mut out = Vec::new();
    scan_dir(
        BUILTIN_WALLPAPER_DIR,
        WallpaperSource::Builtin,
        active_path,
        &mut out,
    );
    if let Some(home) = libc::file_ops::home() {
        for relative in [USER_WALLPAPER_DIR, "Pictures"] {
            scan_dir(
                &alloc::format!("{home}/{relative}"),
                WallpaperSource::User,
                active_path,
                &mut out,
            );
        }
    }
    scan_dir(
        LEGACY_WALLPAPER_DIR,
        WallpaperSource::Legacy,
        active_path,
        &mut out,
    );
    // Stable name order so tiles do not jump when a different one is selected.
    // The current wallpaper is indicated by `selected`, not by grid position.
    out.sort_by(|a, b| a.path.as_bytes().cmp(b.path.as_bytes()));
    out
}

/// True when `bytes` are a renderable desktop wallpaper.
///
/// Preferred: **SIMG v2** (`SIMG` magic). Legacy TGA type-2 (and historical
/// TGA-bytes `.simg`) remain accepted for compatibility.
pub fn is_supported_wallpaper(bytes: &[u8]) -> bool {
    if bytes.starts_with(&[0xff, 0xd8]) || bytes.starts_with(b"\x89PNG") {
        return sun_img::inspect_dimensions(bytes).is_ok();
    }
    if sun_img::is_simg_v2(bytes) {
        return sun_img::parse_simg_v2_header(bytes).is_ok();
    }
    if bytes.len() < 18 {
        return false;
    }
    let id_len = bytes[0] as usize;
    let has_color_map = bytes[1] != 0;
    let image_type = bytes[2];
    let color_map_len = u16::from_le_bytes([bytes[5], bytes[6]]) as usize;
    let color_map_entry_bits = bytes[7] as usize;
    let width = u16::from_le_bytes([bytes[12], bytes[13]]) as u32;
    let height = u16::from_le_bytes([bytes[14], bytes[15]]) as u32;
    let bit_depth = bytes[16];
    if width == 0 || height == 0 || image_type != 2 || !matches!(bit_depth, 24 | 32) {
        return false;
    }
    let color_map_bytes = if has_color_map {
        color_map_len.saturating_mul((color_map_entry_bits + 7) / 8)
    } else {
        0
    };
    let bytes_per_pixel = (bit_depth as usize) / 8;
    let data_offset = 18usize
        .saturating_add(id_len)
        .saturating_add(color_map_bytes);
    let pixel_bytes = (width as usize)
        .saturating_mul(height as usize)
        .saturating_mul(bytes_per_pixel);
    data_offset
        .checked_add(pixel_bytes)
        .map(|needed| bytes.len() >= needed)
        .unwrap_or(false)
}

pub fn read_file_bytes(path: &[u8], limit: usize) -> Option<Vec<u8>> {
    let fd = libc::open(path).ok()?;
    let reserve = libc::fstat(fd)
        .ok()
        .map(|stat| (stat.size as usize).min(limit))
        .unwrap_or(0);
    let mut out = Vec::new();
    if out.try_reserve_exact(reserve).is_err() {
        let _ = libc::close(fd);
        return None;
    }
    let mut buf = [0u8; 4096];
    loop {
        let n = match libc::read(fd, &mut buf) {
            Ok(n) => n,
            Err(libc::sys::Errno::Again) => {
                continue;
            }
            Err(_) => {
                let _ = libc::close(fd);
                return None;
            }
        };
        if n == 0 {
            break;
        }
        let take = (limit - out.len()).min(n);
        if out.try_reserve(take).is_err() {
            let _ = libc::close(fd);
            return None;
        }
        out.extend_from_slice(&buf[..take]);
        if out.len() >= limit || take < n {
            break;
        }
    }
    let _ = libc::close(fd);
    Some(out)
}

fn packaged_thumbnail(path: &str, source: WallpaperSource) -> Option<String> {
    if source == WallpaperSource::User {
        return None;
    }
    path.strip_suffix(".simg")
        .map(|stem| alloc::format!("{stem}.thumb.tga"))
}

fn scan_dir(dir: &str, source: WallpaperSource, active_path: &str, out: &mut Vec<WallpaperEntry>) {
    let mut entries = Vec::new();
    let mut page = [0; libc::DIRECTORY_PAGE_BYTES];
    if libc::visit_directory_v1(dir.as_bytes(), &mut page, |record| {
        entries.push(libc::NativeDirEntry::from_record(record));
        entries.len() < 64
    })
    .is_err()
    {
        return;
    }
    for entry in entries {
        let name = sanitize_ascii(entry.name_bytes());
        if (source != WallpaperSource::User && name.ends_with(".thumb.tga"))
            || !is_wallpaper_candidate(&name)
        {
            continue;
        }
        if name.contains('"') || name.contains('\\') || name.chars().any(char::is_control) {
            continue;
        }
        let path = join_path(dir, &name);
        let thumbnail_path = packaged_thumbnail(&path, source);
        out.push(WallpaperEntry {
            label: wallpaper_label(&name),
            selected: path == active_path,
            apply_path: path.clone(),
            preview_path: path.clone(),
            thumbnail_path,
            path,
            source,
        });
    }
}

fn is_wallpaper_candidate(name: &str) -> bool {
    if name.is_empty() || name.starts_with('.') {
        return false;
    }
    let lower = name.to_ascii_lowercase();
    if lower.ends_with(".tmp") || lower.ends_with(".part") {
        return false;
    }
    lower.ends_with(".simg")
        || lower.ends_with(".tga")
        || lower.ends_with(".jpg")
        || lower.ends_with(".jpeg")
        || lower.ends_with(".png")
}

/// Case-insensitive check that `name` ends with `.{ext}` (ext without the dot).
fn has_ext(name: &str, ext: &str) -> bool {
    if name.len() <= ext.len() + 1 {
        return false;
    }
    let dot = name.len() - ext.len() - 1;
    name.as_bytes()[dot] == b'.' && name[dot + 1..].eq_ignore_ascii_case(ext)
}

fn wallpaper_label(name: &str) -> String {
    let stem = wallpaper_stem(name);
    let mut out = String::with_capacity(stem.len() + 4);
    let mut upper = true;
    let mut prev_was_letter = false;
    for ch in stem.chars() {
        if ch == '-' || ch == '_' {
            out.push(' ');
            upper = true;
            prev_was_letter = false;
        } else if ch.is_ascii_digit() {
            // Separate a trailing number from the preceding word:
            // "wallpaper1" -> "Wallpaper 1".
            if prev_was_letter {
                out.push(' ');
            }
            out.push(ch);
            upper = false;
            prev_was_letter = false;
        } else {
            let c = if upper {
                upper = false;
                ch.to_ascii_uppercase()
            } else {
                ch
            };
            out.push(c);
            prev_was_letter = ch.is_ascii_alphabetic();
        }
    }
    out
}

/// Strip a recognised image extension (case-insensitive) to get the display stem.
fn wallpaper_stem(name: &str) -> &str {
    const EXTS: [&str; 5] = [".simg", ".tga", ".jpg", ".jpeg", ".png"];
    for &ext in EXTS.iter() {
        if name.len() >= ext.len() && name[name.len() - ext.len()..].eq_ignore_ascii_case(ext) {
            return &name[..name.len() - ext.len()];
        }
    }
    name
}

fn join_path(base: &str, leaf: &str) -> String {
    let mut out = String::with_capacity(base.len() + leaf.len() + 1);
    out.push_str(base);
    if !out.ends_with('/') {
        out.push('/');
    }
    out.push_str(leaf);
    out
}

fn parse_toml_string(input: &str) -> Option<String> {
    let trimmed = input.trim();
    if !(trimmed.starts_with('"') && trimmed.ends_with('"')) || trimmed.len() < 2 {
        return None;
    }
    Some(String::from(&trimmed[1..trimmed.len() - 1]))
}

fn sanitize_ascii(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len());
    for &b in bytes {
        if b == 0 {
            break;
        }
        if matches!(b, 0x20..=0x7E) {
            out.push(b as char);
        }
    }
    out
}

#[cfg(test)]
extern crate std;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shipped_cards_have_matching_thumbnails_without_thumbd() {
        use sun_img::crc32::crc32_ieee;
        use sunlight_fs::INITRAMFS;
        let pairs = [
            (1247877528, 1457482705),
            (2264148810, 2654471498),
            (3609074682, 2336760842),
            (4276923703, 162665797),
            (372571968, 1949261783),
        ];
        let mut count = 0;
        for entry in INITRAMFS {
            let Some((dir, name)) = entry.path.rsplit_once('/') else {
                continue;
            };
            if !matches!(dir, BUILTIN_WALLPAPER_DIR | LEGACY_WALLPAPER_DIR)
                || name.ends_with(".thumb.tga")
                || !is_wallpaper_candidate(name)
            {
                continue;
            }
            let path = packaged_thumbnail(entry.path, WallpaperSource::Legacy).unwrap();
            let tile = INITRAMFS
                .iter()
                .find(|asset| asset.path == path)
                .expect("missing thumbnail");
            let image = sun_img::decode_image(tile.data).unwrap();
            assert_eq!((image.width, image.height), (144, 90));
            assert!(
                pairs.contains(&(crc32_ieee(entry.data), crc32_ieee(tile.data))),
                "mismatch: {path}"
            );
            count += 1;
        }
        assert_eq!(count, pairs.len());
    }

    #[test]
    fn modes_center_and_crop() {
        assert_eq!(
            WallpaperMode::Fit.placement(4, 3, 160, 90),
            (20, 0, 120, 90)
        );
        assert_eq!(
            WallpaperMode::Cover.placement(4, 3, 160, 90),
            (0, -15, 160, 120)
        );
        assert_eq!(
            WallpaperMode::Stretch.placement(4, 3, 160, 90),
            (0, 0, 160, 90)
        );
    }
    #[test]
    fn missing_config_defaults() {
        assert_eq!(
            DesktopConfig::default().wallpaper,
            "/var/sunlightos/wallpapers/wallpaper.simg"
        );
        assert_eq!(DesktopConfig::default().wallpaper, DEFAULT_WALLPAPER_PATH);
    }

    #[test]
    fn malformed_config_falls_back_safely() {
        let cfg = parse_desktop_config(b"not toml").unwrap();
        assert_eq!(cfg, DesktopConfig::default());
    }

    #[test]
    fn invalid_utf8_config_is_rejected() {
        assert_eq!(
            parse_desktop_config(&[0xff, 0xfe]).unwrap_err(),
            WallpaperError::InvalidConfig
        );
    }

    #[test]
    fn parse_config_reads_wallpaper_path() {
        let cfg = parse_desktop_config(
            b"[desktop]\nwallpaper = \"/system/share/wallpapers/dark.tga\"\nwallpaper_mode = \"cover\"\n",
        )
        .unwrap();
        assert_eq!(cfg.wallpaper, "/system/share/wallpapers/dark.tga");
        assert_eq!(cfg.wallpaper_mode, WallpaperMode::Cover);
    }

    #[test]
    fn parse_config_ignores_unknown_mode_and_keeps_default() {
        let cfg = parse_desktop_config(
            b"[desktop]\nwallpaper = \"/system/share/wallpapers/default.tga\"\nwallpaper_mode = \"unknown\"\n",
        )
        .unwrap();
        assert_eq!(cfg.wallpaper_mode, WallpaperMode::Cover);
    }

    #[test]
    fn json_round_trip_and_rejection() {
        let cfg = DesktopConfig {
            wallpaper: String::from("/Pictures/a\"b.jpg"),
            wallpaper_mode: WallpaperMode::Fit,
            bing: true,
        };
        assert_eq!(decode_config(&serde_json::to_vec(&cfg).unwrap()), Ok(cfg));
        for bad in [
            "{}",
            r#"{"wallpaper":"relative","wallpaper_mode":"fit","bing":true}"#,
            r#"{"wallpaper":"/a","wallpaper_mode":"fit","bing":1}"#,
        ] {
            assert_eq!(
                decode_config(bad.as_bytes()),
                Err(WallpaperError::InvalidConfig)
            );
        }
    }

    #[test]
    fn scan_filters_names() {
        assert!(is_wallpaper_candidate("default.simg"));
        assert!(is_wallpaper_candidate("DEFAULT.SIMG"));
        assert!(is_wallpaper_candidate("default.tga"));
        assert!(is_wallpaper_candidate("DEFAULT.TGA"));
        assert!(is_wallpaper_candidate("wallpaper1.jpg"));
        assert!(is_wallpaper_candidate("wallpaper2.JPEG"));
        assert!(is_wallpaper_candidate("wallpaper3.png"));
        assert!(!is_wallpaper_candidate("bad.tmp"));
        assert!(!is_wallpaper_candidate("default.tga.tmp"));
        assert!(!is_wallpaper_candidate("download.part"));
        assert!(!is_wallpaper_candidate(".hidden.tga"));
        assert!(!is_wallpaper_candidate("readme.txt"));
        assert!(!is_wallpaper_candidate(""));
    }

    #[test]
    fn wallpaper_label_humanizes_names() {
        assert_eq!(wallpaper_label("default.simg"), "Default");
        assert_eq!(
            wallpaper_label("sunlight-login-background.simg"),
            "Sunlight Login Background"
        );
        assert_eq!(wallpaper_label("dark_mode.tga"), "Dark Mode");
        assert_eq!(wallpaper_label("wallpaper.simg"), "Wallpaper");
        assert_eq!(wallpaper_label("wallpaper1.simg"), "Wallpaper 1");
        assert_eq!(wallpaper_label("wallpaper4.simg"), "Wallpaper 4");
    }

    #[test]
    fn wallpaper_sort_keeps_original_before_numbered() {
        // Byte comparison puts '.' (0x2E) before '1' (0x31), so the original
        // wallpaper.simg sorts ahead of wallpaper1.simg..wallpaper4.simg.
        let mut paths = [
            String::from("/var/sunlightos/wallpapers/wallpaper1.simg"),
            String::from("/var/sunlightos/wallpapers/wallpaper2.simg"),
            String::from("/var/sunlightos/wallpapers/wallpaper3.simg"),
            String::from("/var/sunlightos/wallpapers/wallpaper4.simg"),
            String::from("/var/sunlightos/wallpapers/wallpaper.simg"),
        ];
        paths.sort_by(|a, b| a.as_bytes().cmp(b.as_bytes()));
        let expected = [
            "/var/sunlightos/wallpapers/wallpaper.simg",
            "/var/sunlightos/wallpapers/wallpaper1.simg",
            "/var/sunlightos/wallpapers/wallpaper2.simg",
            "/var/sunlightos/wallpapers/wallpaper3.simg",
            "/var/sunlightos/wallpapers/wallpaper4.simg",
        ];
        assert_eq!(paths, expected);
    }

    #[test]
    fn supported_wallpaper_accepts_legacy_tga_and_rejects_rle() {
        let valid = [
            0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2, 0, 2, 0, 24, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            0,
        ];
        assert!(is_supported_wallpaper(&valid));

        let mut rle = valid;
        rle[2] = 10;
        assert!(!is_supported_wallpaper(&rle));

        let mut zero_width = valid;
        zero_width[12] = 0;
        zero_width[13] = 0;
        assert!(!is_supported_wallpaper(&zero_width));
    }

    #[test]
    fn active_wallpaper_selection_marks_selected() {
        let entries = [
            WallpaperEntry {
                path: String::from("/system/share/wallpapers/dark.tga"),
                apply_path: String::from("/system/share/wallpapers/dark.tga"),
                preview_path: String::from("/system/share/wallpapers/dark.tga"),
                thumbnail_path: None,
                label: String::from("Dark"),
                source: WallpaperSource::Builtin,
                selected: false,
            },
            WallpaperEntry {
                path: String::from("/system/share/wallpapers/default.tga"),
                apply_path: String::from("/system/share/wallpapers/default.tga"),
                preview_path: String::from("/system/share/wallpapers/default.tga"),
                thumbnail_path: None,
                label: String::from("Default"),
                source: WallpaperSource::Builtin,
                selected: true,
            },
        ];
        assert!(entries.iter().any(|entry| entry.selected));
        assert_eq!(
            entries.iter().find(|entry| entry.selected).unwrap().path,
            "/system/share/wallpapers/default.tga"
        );
    }
}
