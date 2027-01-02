//! Immutable desktop metadata. Numeric slots belong to shell-appstate.
//! Search terms are hints only and never grant launch authority.
use crate::{app_icons, AppId, APP_COUNT};
use sunlight_ui::image::IconImage;
static ICON_TERMINAL_SVG: &[u8] =
    include_bytes!("../../../docs/icons/SunlightOS/apps/48/utilities-terminal.svg");
static ICON_SETTINGS_SVG: &[u8] =
    include_bytes!("../../../docs/icons/SunlightOS/apps/48/preferences-system.svg");
static ICON_FILES_SVG: &[u8] =
    include_bytes!("../../../docs/icons/SunlightOS/apps/48/org.kde.dolphin.svg");
static ICON_CALC_SVG: &[u8] =
    include_bytes!("../../../docs/icons/SunlightOS/apps/48/galculator.svg");
static ICON_TASKS_SVG: &[u8] =
    include_bytes!("../../../docs/icons/SunlightOS/apps/48/ksysguard.svg");
static ICON_BENCH_SVG: &[u8] = include_bytes!("../../../docs/icons/SunlightOS/apps/48/cpu-x.svg");
static ICON_TEXT_EDITOR_SVG: &[u8] =
    include_bytes!("../../../docs/icons/SunlightOS/apps/48/kate.svg");
static ICON_WRITER_SVG: &[u8] =
    include_bytes!("../../../docs/icons/SunlightOS/apps/48/libreoffice-writer.svg");
static ICON_CALENDAR_SVG: &[u8] =
    include_bytes!("../../../docs/icons/SunlightOS/apps/48/org.kde.merkuro.calendar.svg");
static ICON_DEVICES_SVG: &[u8] =
    include_bytes!("../../../docs/icons/SunlightOS/apps/48/hwinfo.svg");
static ICON_API_LAB_SVG: &[u8] =
    include_bytes!("../../../docs/icons/SunlightOS/apps/48/apifox.svg");
static ICON_EMPIRES_SVG: &[u8] =
    include_bytes!("../../../docs/icons/SunlightOS/apps/symbolic/empires-symbolic.svg");
static ICON_SILICON_ECHOES_SVG: &[u8] =
    include_bytes!("../../../docs/icons/SunlightOS/apps/symbolic/clock-app-symbolic.svg");
static ICON_WELCOME_SVG: &[u8] = include_bytes!("../../../docs/icons/SunlightOS/apps/48/about.svg");
static ICON_VOICE_RECORDER_SVG: &[u8] =
    include_bytes!("../../../docs/icons/SunlightOS/devices/16/audio-input-microphone.svg");
static ICON_DOCUMENT_VIEWER_SVG: &[u8] =
    include_bytes!("../../../docs/icons/SunlightOS/apps/48/mupdf.svg");
static ICON_SUNLIGHT_SCENE_SVG: &[u8] =
    include_bytes!("../../../SunlightScene.sunapp/Resources/icon.svg");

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

pub(crate) static APPS: [AppRecord; APP_COUNT] = [
    AppRecord {
        app_id: AppId::Terminal,
        canonical: "terminal",
        manifest: None,
        name: "Terminal",
        category: "Utilities",
        aliases: &["term", "console", "shell", "tty"],
        keywords: &["command", "cli", "bash"],
        path: "/bin/sunlight-terminal",
        command: b"terminal",
        trace: "app=terminal",
        icon: ICON_TERMINAL_SVG,
        visible: true,
    },
    AppRecord {
        app_id: AppId::Chronos,
        canonical: "chronos",
        manifest: Some("org.sunlight.chronos.shell"),
        name: "Chronos",
        category: "Compatibility",
        aliases: &["dos", "chronos", "msdos"],
        keywords: &["compatibility", "dos"],
        path: "/Applications/ChronosDosShell.sunapp",
        command: b"sunlight-dos-terminal",
        trace: "app=chronos",
        icon: ICON_TERMINAL_SVG,
        visible: true,
    },
    AppRecord {
        app_id: AppId::Calculator,
        canonical: "calculator",
        manifest: None,
        name: "Calculator",
        category: "Utilities",
        aliases: &["calc", "math"],
        keywords: &["arithmetic", "numbers"],
        path: "/bin/calculator",
        command: b"calculator",
        trace: "app=calculator",
        icon: ICON_CALC_SVG,
        visible: true,
    },
    AppRecord {
        app_id: AppId::Files,
        canonical: "files",
        manifest: None,
        name: "Files",
        category: "System",
        aliases: &[
            "files",
            "folders",
            "documents",
            "home",
            "dolphin",
            "Sunlight Files",
        ],
        keywords: &["file manager", "browse", "folder"],
        path: "/bin/sunlight-files",
        command: b"files",
        trace: "app=files",
        icon: ICON_FILES_SVG,
        visible: true,
    },
    AppRecord {
        app_id: AppId::Settings,
        canonical: "settings",
        manifest: None,
        name: "Settings",
        category: "System",
        aliases: &[
            "settings",
            "preferences",
            "control panel",
            "system",
            "System Preferences",
        ],
        keywords: &[
            "network",
            "ethernet",
            "ip",
            "display",
            "date",
            "time",
            "timezone",
            "clock",
            "ntp",
            "sound",
            "audio",
            "volume",
            "تنظیمات",
            "شبکه",
        ],
        path: "/bin/control-panel",
        command: b"settings",
        trace: "app=control-panel",
        icon: ICON_SETTINGS_SVG,
        visible: true,
    },
    AppRecord {
        app_id: AppId::Tasks,
        canonical: "tasks",
        manifest: None,
        name: "System Monitor",
        category: "System",
        aliases: &[
            "tasks",
            "processes",
            "monitor",
            "task manager",
            "tasks monitor",
        ],
        keywords: &["cpu", "memory", "ram", "telemetry", "process"],
        path: "/bin/sunlight-tasks",
        command: b"tasks",
        trace: "app=tasks",
        icon: ICON_TASKS_SVG,
        visible: true,
    },
    AppRecord {
        app_id: AppId::Bench,
        canonical: "bench",
        manifest: None,
        name: "Sunlight Bench",
        category: "Utilities",
        aliases: &["bench", "benchmark"],
        keywords: &["performance", "cpu-x"],
        path: "/bin/sunbench",
        command: b"bench",
        trace: "app=bench",
        icon: ICON_BENCH_SVG,
        visible: true,
    },
    AppRecord {
        app_id: AppId::TextEditor,
        canonical: "sunlight-edit",
        manifest: None,
        name: "Text Editor",
        category: "Productivity",
        aliases: &["edit", "editor", "notes", "kate", "texteditor"],
        keywords: &["text", "write"],
        path: "/bin/sunlight-edit",
        command: b"sunlight-edit",
        trace: "app=sunlight-edit",
        icon: ICON_TEXT_EDITOR_SVG,
        visible: true,
    },
    AppRecord {
        app_id: AppId::Writer,
        canonical: "sunlight-writer",
        manifest: None,
        name: "Sunlight Writer",
        category: "Productivity",
        aliases: &["writer", "word"],
        keywords: &["document", "office"],
        path: "/bin/sunlight-writer",
        command: b"sunlight-writer",
        trace: "app=sunlight-writer",
        icon: ICON_WRITER_SVG,
        visible: true,
    },
    AppRecord {
        app_id: AppId::Calendar,
        canonical: "calendar",
        manifest: None,
        name: "Sunlight Calendar",
        category: "Productivity",
        aliases: &["calendar", "date", "events"],
        keywords: &["schedule", "month"],
        path: "/bin/sunlight-calendar",
        command: b"calendar",
        trace: "app=sunlight-calendar",
        icon: ICON_CALENDAR_SVG,
        visible: true,
    },
    AppRecord {
        app_id: AppId::Devices,
        canonical: "sunlight-devices",
        manifest: None,
        name: "Sunlight Devices",
        category: "System",
        aliases: &["devices", "hardware", "hwinfo"],
        keywords: &["usb", "pci", "device"],
        path: "/bin/sunlight-devices",
        command: b"sunlight-devices",
        trace: "app=sunlight-devices",
        icon: ICON_DEVICES_SVG,
        visible: true,
    },
    AppRecord {
        app_id: AppId::RappidRabbit,
        canonical: "rappid-rabbit",
        manifest: None,
        name: "Rappid Rabbit",
        category: "Network",
        aliases: &["browser", "web", "internet", "rabbit", "rappidrabbit"],
        keywords: &["http", "www", "surf"],
        path: "/bin/rappid-rabbit",
        command: b"rappid-rabbit",
        trace: "app=rappid-rabbit",
        icon: app_icons::RABBIT_REGULAR,
        visible: true,
    },
    AppRecord {
        app_id: AppId::ApiLab,
        canonical: "sunlight-api-lab",
        manifest: None,
        name: "Sunlight API Lab",
        category: "Network",
        aliases: &["api", "apilab", "http client"],
        keywords: &["rest", "request"],
        path: "/bin/sunlight-api-lab",
        command: b"sunlight-api-lab",
        trace: "app=sunlight-api-lab",
        icon: ICON_API_LAB_SVG,
        visible: true,
    },
    AppRecord {
        app_id: AppId::Mines,
        canonical: "sunlight-mines",
        manifest: None,
        name: "Sunlight Mines",
        category: "Compatibility",
        aliases: &["mines"],
        keywords: &[],
        path: "/Applications/SunlightMines.sunapp",
        command: b"sunlight-mines",
        trace: "app=sunlight-mines",
        icon: crate::ICON_GENERIC_APP_SVG,
        visible: false,
    },
    AppRecord {
        app_id: AppId::SiliconEchoes,
        canonical: "silicon-echoes",
        manifest: None,
        name: "Silicon Echoes: 1993",
        category: "Games",
        aliases: &["silicon", "echoes", "1993", "siliconechoes"],
        keywords: &["game", "retro"],
        path: "/bin/silicon-echoes",
        command: b"silicon-echoes",
        trace: "app=silicon-echoes",
        icon: ICON_SILICON_ECHOES_SVG,
        visible: true,
    },
    AppRecord {
        app_id: AppId::Welcome,
        canonical: "welcome",
        manifest: Some("org.sunlight.welcome"),
        name: "Welcome to SunlightOS",
        category: "System",
        aliases: &["welcome", "onboarding", "tour"],
        keywords: &["help", "wizard", "start"],
        path: "/bin/welcome",
        command: b"welcome",
        trace: "app=welcome",
        icon: ICON_WELCOME_SVG,
        visible: true,
    },
    AppRecord {
        app_id: AppId::WiseOwl,
        canonical: "wiseowl",
        manifest: Some("org.sunlight.wiseowl"),
        name: "Wise Owl",
        category: "System",
        aliases: &["wiseowl", "wise-owl", "wiseowl-console"],
        keywords: &["assistant", "chat", "knowledge"],
        path: "/bin/wiseowl",
        command: b"wiseowl",
        trace: "app=wiseowl",
        icon: app_icons::WISE_OWL_REGULAR,
        visible: true,
    },
    AppRecord {
        app_id: AppId::MelodyMina,
        canonical: "melody-mina",
        manifest: None,
        name: "Melody Mina",
        category: "Multimedia",
        aliases: &["music", "player", "melody", "melodymina"],
        keywords: &["audio", "playlist", "media"],
        path: "/bin/melody-mina",
        command: b"/bin/melody-mina",
        trace: "app=melody-mina",
        icon: app_icons::MELODY_MINA_REGULAR,
        visible: true,
    },
    AppRecord {
        app_id: AppId::VoiceRecorder,
        canonical: "voice-recorder",
        manifest: Some("org.sunlight.voice-recorder"),
        name: "Voice Recorder",
        category: "Multimedia",
        aliases: &["recorder", "sunlight-voice-recorder", "voicerecorder"],
        keywords: &["microphone", "record", "audio", "wav"],
        path: "/bin/voice-recorder",
        command: b"/bin/voice-recorder",
        trace: "app=voice-recorder",
        icon: ICON_VOICE_RECORDER_SVG,
        visible: true,
    },
    AppRecord {
        app_id: AppId::DocumentViewer,
        canonical: "sunlight-docview",
        manifest: None,
        name: "Document Viewer",
        category: "Productivity",
        aliases: &[
            "pdf",
            "document",
            "docview",
            "sunlight-docview",
            "documentviewer",
        ],
        keywords: &["pdf", "postscript", "epub", "documents"],
        path: "/bin/sunlight-docview",
        command: b"/bin/sunlight-docview",
        trace: "app=sunlight-docview",
        icon: ICON_DOCUMENT_VIEWER_SVG,
        visible: true,
    },
    AppRecord {
        app_id: AppId::Empires,
        canonical: "sunlight-empires",
        manifest: Some("org.sunlight.empires"),
        name: "Sunlight Empires",
        category: "Games",
        aliases: &["empires", "rts", "sunlightempires"],
        keywords: &["game", "strategy", "civilization"],
        path: "/bin/sunlight-empires",
        command: b"/bin/sunlight-empires",
        trace: "app=sunlight-empires",
        icon: ICON_EMPIRES_SVG,
        visible: true,
    },
    AppRecord {
        app_id: AppId::DosNavigator,
        canonical: "dos-navigator",
        manifest: None,
        name: "DOS Navigator",
        category: "Compatibility",
        aliases: &["dosnavigator"],
        keywords: &[],
        path: "/Applications/DosNavigator.sunapp",
        command: b"dos-navigator",
        trace: "app=dos-navigator",
        icon: crate::ICON_GENERIC_APP_SVG,
        visible: false,
    },
    AppRecord {
        app_id: AppId::Btop,
        canonical: "btop",
        manifest: Some("org.sunlight.helios.btop"),
        name: "btop",
        category: "System",
        aliases: &["system monitor"],
        keywords: &["cpu", "memory", "disks", "network", "processes"],
        path: "/Applications/Btop.sunapp",
        command: b"btop",
        trace: "app=btop",
        icon: include_bytes!("../../../Btop.sunapp/Resources/icon.tga"),
        visible: true,
    },
    AppRecord {
        app_id: AppId::Git,
        canonical: "git",
        manifest: Some("org.sunlight.helios.git"),
        name: "Git",
        category: "Development",
        aliases: &["version control"],
        keywords: &["repository", "commit", "branch"],
        path: "/Applications/Git.sunapp",
        command: b"git",
        trace: "app=git",
        icon: include_bytes!("../../../Git.sunapp/Resources/icon.svg"),
        visible: true,
    },
    AppRecord {
        app_id: AppId::Clock,
        canonical: "clock",
        manifest: None,
        name: "Sunlight Clock",
        category: "Utilities",
        aliases: &["clock", "sunlight-clock"],
        keywords: &["analog", "digital", "timezone"],
        path: "/bin/sunlight-clock",
        command: b"clock",
        trace: "app=sunlight-clock",
        icon: super::ICON_CLOCK_SVG,
        visible: true,
    },
    AppRecord {
        app_id: AppId::CertificateManager,
        canonical: "certificate-manager",
        manifest: None,
        name: "Certificate Manager",
        category: "System",
        aliases: &["certificatemanager", "certificates", "certs"],
        keywords: &[],
        path: "/bin/certificate-manager",
        command: b"/bin/certificate-manager",
        trace: "app=certificate-manager",
        icon: include_bytes!(
            "../../../docs/icons/SunlightOS/mimetypes/32/application-certificate.svg"
        ),
        visible: true,
    },
    AppRecord {
        app_id: AppId::Scene,
        canonical: "sunlight-scene",
        manifest: Some("org.sunlight.sunlight-scene"),
        name: "Sunlight Scene",
        category: "Multimedia",
        aliases: &[
            "scene",
            "video",
            "video player",
            "sunlight-scene",
            "sunlightscene",
        ],
        keywords: &["multimedia", "avi", "mjpeg", "movie"],
        path: "/bin/sunlight-scene",
        command: b"/bin/sunlight-scene",
        trace: "app=sunlight-scene",
        icon: ICON_SUNLIGHT_SCENE_SVG,
        visible: true,
    },
];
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
