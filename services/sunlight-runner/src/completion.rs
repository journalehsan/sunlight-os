use alloc::{format, string::String, vec::Vec};
use core::sync::atomic::{AtomicU32, Ordering};
use sunlight_libc::{self as libc, sun_exec, DIRECTORY_PAGE_BYTES, FT_DIR, FT_FILE};

use crate::command;

pub const ROWS: usize = 4;
const MAX_DIRECTORY_ENTRIES: usize = 384;
const HISTORY_LIMIT: usize = 20;
const HISTORY_BYTES: usize = HISTORY_LIMIT * 65;

#[derive(Clone)]
pub struct Suggestion {
    pub value: String,
    pub description: &'static str,
    pub directory: bool,
    pub app: bool,
}

struct Job {
    serial: u32,
    prefix: String,
    history: Vec<String>,
}

pub struct ResultRows {
    pub serial: u32,
    pub rows: Vec<Suggestion>,
}

static WAKE: AtomicU32 = AtomicU32::new(0);
static JOB: spin::Mutex<Option<Job>> = spin::Mutex::new(None);
static RESULT: spin::Mutex<Option<ResultRows>> = spin::Mutex::new(None);
static HISTORY: spin::Mutex<Option<Vec<String>>> = spin::Mutex::new(None);

pub fn start() -> bool {
    unsafe { libc::thread::spawn_with_stack(worker, core::ptr::null_mut(), 128 * 1024, false) }
        .is_ok()
}

fn futex(op: u64, value: u32, deadline: u64) {
    unsafe {
        libc::sys::syscall4(
            libc::sys::SYS_NATIVE_FUTEX,
            WAKE.as_ptr() as u64,
            op,
            value as u64,
            deadline,
        );
    }
}

pub fn submit(serial: u32, prefix: String, history: Vec<String>) {
    *JOB.lock() = Some(Job {
        serial,
        prefix,
        history,
    });
    WAKE.fetch_add(1, Ordering::Release);
    futex(1, 1, 0);
}

pub fn take() -> Option<ResultRows> {
    RESULT.lock().take()
}

pub fn take_history() -> Option<Vec<String>> {
    HISTORY.lock().take()
}

extern "C" fn worker(_: *mut u8) -> *mut u8 {
    *HISTORY.lock() = Some(load_history());
    loop {
        let generation = WAKE.load(Ordering::Acquire);
        let job = JOB.lock().take();
        if let Some(job) = job {
            let rows = complete(&job.prefix, &job.history, || {
                WAKE.load(Ordering::Acquire) != generation
            });
            *RESULT.lock() = Some(ResultRows {
                serial: job.serial,
                rows,
            });
        } else {
            futex(0, generation, u64::MAX);
        }
    }
}

fn history_key() -> String {
    format!("account:{}:run.recent.v1", libc::getuid())
}

pub fn trusted_history_name(name: &str) -> bool {
    matches!(name, "sshl" | "sh" | "ssh")
        || sun_exec::application_registry()
            .iter()
            .any(|entry| entry.canonical_id() == name)
}

fn load_history() -> Vec<String> {
    let mut bytes = [0; HISTORY_BYTES];
    let Some(len) = sunlight_ipc::notification_kv_get_into(&history_key(), &mut bytes) else {
        return Vec::new();
    };
    let Ok(text) = core::str::from_utf8(&bytes[..len]) else {
        return Vec::new();
    };
    let mut history = Vec::new();
    for name in text.lines().filter(|name| trusted_history_name(name)) {
        if !history.iter().any(|entry| entry == name) {
            history.push(String::from(name));
            if history.len() == HISTORY_LIMIT {
                break;
            }
        }
    }
    history
}

pub fn remember(history: &mut Vec<String>, name: &str) {
    if !trusted_history_name(name) {
        return;
    }
    history.retain(|entry| entry != name);
    history.insert(0, String::from(name));
    history.truncate(HISTORY_LIMIT);
    let _ = save_history(history);
}

pub fn save_history(history: &[String]) -> bool {
    sunlight_ipc::notification_kv_put(&history_key(), history.join("\n").as_bytes())
}

fn prefix_match(name: &str, prefix: &str) -> bool {
    name.as_bytes()
        .get(..prefix.len())
        .is_some_and(|start| start.eq_ignore_ascii_case(prefix.as_bytes()))
}

fn complete(prefix: &str, history: &[String], cancelled: impl Fn() -> bool) -> Vec<Suggestion> {
    let mut rows = Vec::new();
    if prefix.starts_with('/') || prefix == "~" || prefix.starts_with("~/") {
        paths(prefix, &mut rows, &cancelled);
        return rows;
    }
    for name in history.iter().filter(|name| prefix_match(name, prefix)) {
        if cancelled() {
            return rows;
        }
        if command_available(name) {
            add(&mut rows, prefix, name, "Recent", false, true);
        }
    }
    if prefix.is_empty() {
        return rows;
    }
    for entry in sun_exec::application_registry() {
        for name in core::iter::once(entry.canonical_id())
            .chain(entry.aliases().iter().map(|alias| alias.value()))
        {
            if cancelled() {
                return rows;
            }
            if prefix_match(name, prefix) && command_available(name) {
                add(&mut rows, prefix, name, entry.display_name(), false, true);
            }
        }
    }
    for path in sun_exec::EXECUTABLE_SEARCH_DIRS {
        visit(path, &cancelled, |name| {
            if prefix_match(name, prefix) && command_available(name) {
                let description = match name {
                    "sshl" => "Sunlight Shell",
                    "sh" => "Sunlight Shell alias",
                    "ssh" => "SSH client",
                    _ => "Executable",
                };
                add(&mut rows, prefix, name, description, false, false);
            }
        });
    }
    rows
}

fn add(
    rows: &mut Vec<Suggestion>,
    prefix: &str,
    name: &str,
    description: &'static str,
    directory: bool,
    app: bool,
) {
    if rows.iter().any(|entry| entry.value == name) {
        return;
    }
    let rank = |value: &str| (value != prefix, value.len());
    let position = if prefix.is_empty() {
        rows.len()
    } else {
        rows.iter()
            .position(|entry| rank(&entry.value) > rank(name))
            .unwrap_or(rows.len())
    };
    let limit = if prefix.is_empty() {
        HISTORY_LIMIT
    } else {
        ROWS
    };
    if position < limit {
        if rows.len() == limit {
            rows.pop();
        }
        rows.insert(
            position,
            Suggestion {
                value: String::from(name),
                description,
                directory,
                app,
            },
        );
    }
}

fn visible_mode(stat: libc::Stat, required: u16) -> bool {
    let uid = libc::getuid();
    let mode = if uid == 0 {
        (stat.mode | (stat.mode >> 3) | (stat.mode >> 6)) & 7
    } else if uid == u64::from(stat.uid) {
        (stat.mode >> 6) & 7
    } else if libc::getgid() == u64::from(stat.gid) {
        (stat.mode >> 3) & 7
    } else {
        stat.mode & 7
    };
    mode & required == required
}

fn visit(path: &str, cancelled: &impl Fn() -> bool, mut accept: impl FnMut(&str)) {
    if !libc::stat(path.as_bytes())
        .is_ok_and(|stat| stat.file_type == FT_DIR && visible_mode(stat, 5))
    {
        return;
    }
    let mut page = [0; DIRECTORY_PAGE_BYTES];
    let mut count = 0;
    let _ = libc::visit_directory_v1(path.as_bytes(), &mut page, |entry| {
        if count == MAX_DIRECTORY_ENTRIES || cancelled() {
            return false;
        }
        count += 1;
        if let Ok(name) = core::str::from_utf8(entry.name) {
            if !name.is_empty() && !name.contains('/') && !name.chars().any(char::is_control) {
                accept(name);
            }
        }
        true
    });
}

fn command_available(name: &str) -> bool {
    let Ok((path, len)) = sun_exec::inspect_command(name.as_bytes()) else {
        return false;
    };
    let path = &path[..len];
    libc::stat(path).is_ok_and(|stat| match stat.file_type {
        FT_FILE => visible_mode(stat, 1),
        FT_DIR if path.ends_with(b".sunapp") => {
            visible_mode(stat, 5)
                && core::str::from_utf8(path)
                    .ok()
                    .is_some_and(|bundle| readable_file(&format!("{bundle}/Manifest.toml")))
        }
        _ => false,
    })
}

fn readable_file(path: &str) -> bool {
    libc::stat(path.as_bytes()).is_ok_and(|stat| stat.file_type == FT_FILE && visible_mode(stat, 4))
        && libc::open(path.as_bytes()).is_ok_and(|fd| {
            let _ = libc::close(fd);
            true
        })
}

fn paths(prefix: &str, rows: &mut Vec<Suggestion>, cancelled: &impl Fn() -> bool) {
    let spelling = if prefix == "~" { "~/" } else { prefix };
    let Some((base, leaf)) = spelling.rsplit_once('/') else {
        return;
    };
    let display_dir = format!("{base}/");
    let Some(directory) = command::expand_home(&display_dir, libc::env::getenv(b"HOME")) else {
        return;
    };
    visit(&directory, cancelled, |name| {
        if !name.starts_with(leaf)
            || (name.starts_with('.') && !leaf.starts_with('.'))
            || matches!(name, "." | "..")
        {
            return;
        }
        let actual = format!("{directory}{name}");
        let Ok(stat) = libc::stat(actual.as_bytes()) else {
            return;
        };
        if stat.file_type == FT_DIR && visible_mode(stat, 5) {
            if actual.ends_with(".sunapp") && readable_file(&format!("{actual}/Manifest.toml")) {
                add(
                    rows,
                    prefix,
                    &format!("{display_dir}{name}"),
                    "Application bundle",
                    false,
                    true,
                );
            } else {
                let mut probe = [0; DIRECTORY_PAGE_BYTES];
                if libc::with_native_path(actual.as_bytes(), |path| {
                    libc::read_dir_v1(path, 0, &mut probe)
                })
                .is_ok()
                {
                    add(
                        rows,
                        prefix,
                        &format!("{display_dir}{name}/"),
                        "Folder",
                        true,
                        false,
                    );
                }
            }
        } else if stat.file_type == FT_FILE && readable_file(&actual) {
            add(
                rows,
                prefix,
                &format!("{display_dir}{name}"),
                if visible_mode(stat, 1) {
                    "Executable"
                } else {
                    "File"
                },
                false,
                false,
            );
        }
    });
}
