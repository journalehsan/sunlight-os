//! Immutable desktop metadata. Numeric slots belong to shell-appstate.
//! Search terms are hints only and never grant launch authority.
use crate::{AppId, APP_COUNT};
use sunlight_ui::image::IconImage;
macro_rules! asset {
    ($path:literal) => {
        include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../", $path))
    };
}

#[derive(Clone, Copy)]
pub(crate) struct AppRecord {
    pub app_id: AppId,
    pub canonical: &'static str,
    pub manifest: Option<&'static str>,
    pub name: &'static str,
    pub category: &'static str,
    pub aliases: &'static [&'static str],
    pub keywords: &'static [&'static str],
    pub path: &'static str,
    pub command: &'static [u8],
    pub trace: &'static str,
    pub icon: &'static [u8],
    pub visible: bool,
}

macro_rules! desktop_records {
    ($($record:expr,)*) => {
        pub(crate) static APPS: [AppRecord; APP_COUNT] = [$($record,)*];
    };
}
include!("../../../sunlight-libc/src/desktop_records.rs");
const _: () = {
    let mut i = 0;
    while i < APP_COUNT {
        assert!(APPS[i].app_id.index() == i);
        i += 1;
    }
};

pub(crate) fn record(id: AppId) -> &'static AppRecord {
    &APPS[id.index()]
}
pub(crate) fn visible() -> impl Iterator<Item = &'static AppRecord> {
    APPS.iter().filter(|a| a.visible)
}
pub(crate) const VISIBLE_COUNT: usize = {
    let mut i = 0;
    let mut n = 0;
    while i < APP_COUNT {
        if APPS[i].visible {
            n += 1;
        }
        i += 1;
    }
    n
};

/// Resource handles borrow immutable executable data. Tint is applied at draw time.
#[derive(Clone, Copy)]
pub(crate) struct Icons(&'static [Option<IconImage>; APP_COUNT]);
fn parse_icon(bytes: &'static [u8]) -> Option<IconImage> {
    IconImage::parse(bytes)
        .or_else(|_| IconImage::parse(crate::ICON_GENERIC_APP_SVG))
        .ok()
}
impl Icons {
    pub fn load() -> Self {
        static CACHE: std::sync::OnceLock<[Option<IconImage>; APP_COUNT]> =
            std::sync::OnceLock::new();
        Self(CACHE.get_or_init(|| core::array::from_fn(|i| parse_icon(APPS[i].icon))))
    }
    pub fn icon_for_app(&self, id: AppId) -> Option<IconImage> {
        self.0[id.index()]
    }
}

/// Resolve legacy UI references. Only SunExec decides which commands can execute.
pub fn resolve(key: &str) -> Option<&'static AppRecord> {
    APPS.iter()
        .find(|a| a.canonical == key || a.manifest == Some(key) || a.path == key)
        .or_else(|| {
            APPS.iter().find(|a| {
                a.aliases
                    .iter()
                    .any(|alias| alias.eq_ignore_ascii_case(key))
            })
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn copied_records_keep_artwork() {
        let cache = Icons::load();
        for app in visible().copied() {
            assert_eq!(resolve(app.canonical).unwrap().app_id, app.app_id);
            assert_eq!(resolve(app.path).unwrap().app_id, app.app_id);
            for alias in app.aliases {
                assert_eq!(resolve(alias).unwrap().app_id, app.app_id, "{alias}");
            }
            let icon = cache.icon_for_app(app.app_id).unwrap();
            assert_eq!(Some(icon), IconImage::parse(app.icon).ok(), "{}", app.name);
            for size in [24, 40, 48] {
                let raster = icon.rasterize(size, size).unwrap();
                assert!(
                    (0..raster.height)
                        .any(|y| (0..raster.width).any(|x| raster.pixel_argb(x, y) >> 24 != 0)),
                    "{}",
                    app.name
                );
            }
        }
        assert_eq!(
            parse_icon(b"broken"),
            IconImage::parse(crate::ICON_GENERIC_APP_SVG).ok()
        );
    }
    #[test]
    fn identity_and_cache_cost() {
        use std::{hint::black_box, time::Instant};
        let start = Instant::now();
        let cache = Icons::load();
        let init = start.elapsed();
        for _ in 0..1000 {
            for a in &APPS {
                black_box(resolve(black_box(a.canonical)).unwrap());
            }
        }
        let lookup = start.elapsed() - init;
        let now = Instant::now();
        for _ in 0..1000 {
            for a in &APPS {
                black_box(cache.icon_for_app(black_box(a.app_id)));
            }
        }
        println!("records={} handles={} init_or_reuse={init:?} lookups=27000 elapsed={lookup:?} icons=27000 elapsed={:?}",core::mem::size_of_val(&APPS),core::mem::size_of_val(cache.0),now.elapsed());
    }
}

pub fn generic() -> Option<IconImage> {
    static GENERIC: std::sync::OnceLock<Option<IconImage>> = std::sync::OnceLock::new();
    *GENERIC.get_or_init(|| IconImage::parse(crate::ICON_GENERIC_APP_SVG).ok())
}

pub fn symbolic(id: AppId) -> bool {
    sunlight_libc::desktop_apps::IDENTITIES[id.index()].needs_contrast()
}

pub fn remember(recent: &mut Vec<AppId>, id: AppId) {
    if !record(id).visible {
        return;
    }
    recent.retain(|old| *old != id);
    recent.insert(0, id);
    recent.truncate(crate::MAX_RECENT_APPS);
}

#[test]
fn pins_and_history_keep_canonical_slots() {
    let mut recent = Vec::new();
    for (i, &id) in crate::DOCK_PINNED.iter().enumerate() {
        assert!(!crate::DOCK_PINNED[..i].contains(&id));
        assert!(record(id).visible);
        remember(&mut recent, id);
    }
    remember(&mut recent, resolve("term").unwrap().app_id);
    remember(&mut recent, AppId::Terminal);
    assert_eq!(recent[0], AppId::Terminal);
    assert_eq!(recent.len(), crate::DOCK_PINNED.len());
    for id in AppId::all() {
        remember(&mut recent, id);
    }
    assert_eq!(recent.len(), crate::MAX_RECENT_APPS);
    assert!(!recent.contains(&AppId::DosNavigator));
}

/// Include localized aliases approved by SunExec without making UI search
/// terms into shell commands. Build the join once, by exact canonical ID.
pub fn registered_terms(id: AppId) -> impl Iterator<Item = &'static str> {
    use sunlight_libc::sun_exec::{application_registry, RegisteredAlias};
    static TERMS: std::sync::OnceLock<[&'static [RegisteredAlias]; APP_COUNT]> =
        std::sync::OnceLock::new();
    let aliases = TERMS.get_or_init(|| {
        core::array::from_fn(|i| {
            application_registry()
                .iter()
                .find(|app| app.canonical_id() == APPS[i].canonical)
                .map(|app| app.aliases())
                .unwrap_or_default()
        })
    });
    aliases[id.index()]
        .iter()
        .map(|alias| alias.value())
        .chain(record(id).manifest)
}

#[test]
fn commands_are_explicit_or_registered() {
    for app in APPS {
        if app.command == app.path.as_bytes() {
            continue;
        }
        assert!(
            sunlight_libc::sun_exec::application_registry()
                .iter()
                .any(|entry| entry.executable() == app.path.as_bytes()
                    && (entry.canonical_id().as_bytes() == app.command
                        || entry
                            .aliases()
                            .iter()
                            .any(|alias| alias.value().as_bytes() == app.command))),
            "{}",
            app.canonical
        );
    }
}
