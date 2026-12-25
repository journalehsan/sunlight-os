//! Single producer/consumer mailbox: expensive preparation and retirement stay
//! off the display thread. One pending result bounds memory during rapid edits.
use super::*;
use alloc::boxed::Box;
use core::sync::atomic::{AtomicPtr, AtomicU64};
use sunlight_ipc::{IpcMsg, IpcReceiveError};
use sunlight_wallpaper::{
    load_desktop_config, preference, CLOCK_FORMAT, CONFIG_CHANGED, CONFIG_CHANGED_ENDPOINT,
    LEGACY_CONFIG,
};

const COMPAT_POLL_NS: u64 = 500_000_000;
const HINT_MIN_INTERVAL_NS: u64 = 50_000_000;

static SIZE: AtomicU64 = AtomicU64::new(0);
static READY: AtomicPtr<Prepared> = AtomicPtr::new(core::ptr::null_mut());
static RETIRED: AtomicPtr<Prepared> = AtomicPtr::new(core::ptr::null_mut());

pub(super) struct Prepared {
    pub image: Option<Option<Wallpaper>>,
    pub overrides: Option<Vec<IconOverride>>,
}

static CLOCK: core::sync::atomic::AtomicU8 = core::sync::atomic::AtomicU8::new(0);

pub(super) fn twelve_hour(default: bool) -> bool {
    match CLOCK.load(Ordering::Relaxed) {
        12 => true,
        24 => false,
        _ => default,
    }
}

fn refresh_clock() {
    if let Ok(value) = preference(CLOCK_FORMAT) {
        CLOCK.store(
            match value.as_deref() {
                Some(b"12") => 12,
                Some(b"24") => 24,
                _ => 0,
            },
            Ordering::Relaxed,
        );
    }
}

fn now_ns() -> u64 {
    sunlight_ipc::monotonic_now_ns()
        .unwrap_or_else(|_| monotonic_millis().saturating_mul(1_000_000))
}

pub(super) fn load_initial_config() -> (DesktopConfig, Vec<IconOverride>) {
    refresh_clock();
    (
        load_desktop_config().unwrap_or_default(),
        preference(LEGACY_CONFIG)
            .ok()
            .flatten()
            .map(|data| parse_desktop_icon_overrides(&data))
            .unwrap_or_default(),
    )
}

pub(super) fn start() -> bool {
    // No borrowed argument; mailboxes live for the process lifetime.
    if unsafe { libc::thread::spawn(run, core::ptr::null_mut()) }.is_err() {
        debug_log("[VORTEX] wallpaper worker unavailable\n");
        false
    } else {
        true
    }
}

pub(super) fn take(width: u32, height: u32) -> Option<Box<Prepared>> {
    if width == 0 || height == 0 {
        return None;
    }
    SIZE.store(((width as u64) << 32) | height as u64, Ordering::Release);
    if !RETIRED.load(Ordering::Acquire).is_null() {
        return None;
    }
    let ptr = READY.swap(core::ptr::null_mut(), Ordering::AcqRel);
    if ptr.is_null() {
        None
    } else {
        // Acquire transfers sole ownership from the worker to this UI thread.
        Some(unsafe { Box::from_raw(ptr) })
    }
}

pub(super) fn retire(previous: Box<Prepared>) {
    RETIRED.store(Box::into_raw(previous), Ordering::Release);
}

pub(super) fn pending() -> bool {
    !READY.load(Ordering::Acquire).is_null()
}

extern "C" fn run(_: *mut u8) -> *mut u8 {
    let wait = sunlight_ipc::endpoint_create();
    let mut listen = wait.0 != 0;
    if listen {
        let _ = sunlight_ipc::nameserver_register(CONFIG_CHANGED_ENDPOINT, wait);
    }
    let mut cached_config = DesktopConfig::default();
    let mut overrides = Vec::new();
    let mut previous_image = None;
    let mut previous_overrides = Vec::new();
    let mut scan_at = 0;
    let mut hint_at = 0;
    let mut initialized = false;
    let mut awaiting_retirement = false;
    let mut spare = None;
    // Opt-in native regression: six complete worker/UI ownership round trips,
    // then restore the real config. Never writes the user's desktop settings.
    let regression = option_env!("SUNLIGHT_WALLPAPER_RELOAD_TEST").is_some();
    let mut regression_step = 0u8;
    #[cfg(feature = "native-svg")]
    let mut daily = daily::Daily::default();
    loop {
        let retired = RETIRED.swap(core::ptr::null_mut(), Ordering::AcqRel);
        if !retired.is_null() {
            unsafe {
                let mut retired = Box::from_raw(retired);
                spare = retired.image.take().flatten().or(spare);
            }
            awaiting_retirement = false;
            if regression && regression_step < 6 {
                regression_step += 1;
            }
        }
        let now = now_ns();
        if now >= scan_at {
            #[cfg(feature = "native-svg")]
            if !regression {
                daily.poll();
            }
            refresh_clock();
            if let Ok(config) = load_desktop_config() {
                cached_config = config;
            } else if !initialized {
                debug_log("[VORTEX] wallpaper preferences unavailable\n");
            }
            if !initialized {
                overrides = preference(LEGACY_CONFIG)
                    .ok()
                    .flatten()
                    .map(|data| parse_desktop_icon_overrides(&data))
                    .unwrap_or_default();
                initialized = true;
                if option_env!("SUNLIGHT_WALLPAPER_ACTIVITY").is_some() {
                    debug_log("[WALLPAPER-ACTIVITY] parse\n");
                }
            }
            let scanned = now_ns();
            scan_at = scanned.saturating_add(COMPAT_POLL_NS);
            hint_at = scanned.saturating_add(HINT_MIN_INTERVAL_NS);
        }
        let size = SIZE.load(Ordering::Acquire);
        if size != 0 && !awaiting_retirement {
            let test_config;
            let config = if regression && regression_step < 6 {
                test_config = DesktopConfig {
                    wallpaper: String::from(if regression_step % 2 == 0 {
                        "/var/sunlightos/wallpapers/wallpaper1.simg"
                    } else {
                        "/var/sunlightos/wallpapers/wallpaper2.simg"
                    }),
                    ..DesktopConfig::default()
                };
                &test_config
            } else {
                &cached_config
            };
            let mut prepared = Prepared {
                image: None,
                overrides: None,
            };
            if previous_image
                .as_ref()
                .is_none_or(|(previous, previous_size)| {
                    previous != config || *previous_size != size
                })
            {
                previous_image = Some((config.clone(), size));
                let started = monotonic_millis();
                if option_env!("SUNLIGHT_WALLPAPER_ACTIVITY").is_some() {
                    debug_log("[WALLPAPER-ACTIVITY] load\n");
                }
                let (decoded, _) = load_wallpaper_from_config(config);
                let loaded = monotonic_millis();
                let width = (size >> 32) as u32;
                let height = size as u32;
                prepared.image = if let Some(source) = decoded {
                    match Wallpaper::prepare_mode(
                        &source.pixels,
                        source.width,
                        source.height,
                        width,
                        height,
                        spare.take(),
                        config.wallpaper_mode,
                    ) {
                        Some(image) => Some(Some(image)),
                        None => {
                            debug_log("[VORTEX] wallpaper mapping failed; keeping current image\n");
                            None
                        }
                    }
                } else {
                    Some(None)
                };
                if regression {
                    debug_log(&alloc::format!(
                        "[WALLPAPER-TEST] step={} width={} height={} pixels={}\n",
                        regression_step,
                        width,
                        height,
                        prepared
                            .image
                            .as_ref()
                            .and_then(Option::as_ref)
                            .map_or(0, |image| image.pixels().len())
                    ));
                }
                if option_env!("SUNLIGHT_UI_AUDIO_DIAGNOSTICS").is_some() {
                    debug_log(&alloc::format!(
                        "[WALLPAPER] load_decode_ms={} scale_ms={}\n",
                        loaded - started,
                        monotonic_millis() - loaded
                    ));
                }
            }
            if previous_overrides != overrides {
                previous_overrides.clone_from(&overrides);
                prepared.overrides = Some(overrides.clone());
            }
            if prepared.image.is_some() || prepared.overrides.is_some() {
                awaiting_retirement = true;
                READY.store(Box::into_raw(Box::new(prepared)), Ordering::Release);
            }
        }
        if !listen {
            let _ = sunlight_ipc::sleep_until_ns(scan_at);
            continue;
        }
        match sunlight_ipc::ipc_recv_until(wait, scan_at) {
            Ok(message) => {
                sunlight_ipc::ipc_reply(IpcMsg::empty());
                if message.label == CONFIG_CHANGED {
                    scan_at = scan_at.min(hint_at.max(now_ns()));
                }
            }
            Err(IpcReceiveError::Timeout | IpcReceiveError::Interrupted) => {}
            Err(_) => {
                debug_log("[VORTEX] wallpaper notification wait failed; using timed refresh\n");
                let _ = sunlight_ipc::endpoint_destroy(wait);
                listen = false;
            }
        }
    }
}
