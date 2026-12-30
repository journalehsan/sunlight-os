use super::*;
use sunlight_ipc::storage as api;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct Capacity {
    pub total: u64,
    pub available: u64,
}

impl Capacity {
    fn new(unit: u32, blocks: u32, free: u32) -> Option<Self> {
        if !unit.is_power_of_two() || blocks == 0 || free > blocks {
            return None;
        }
        Some(Self {
            total: u64::from(unit) * u64::from(blocks),
            available: u64::from(unit) * u64::from(free),
        })
    }

    pub fn used(self) -> u64 {
        self.total - self.available
    }

    pub fn proportion(self, width: u32) -> u32 {
        (u128::from(self.used()) * u128::from(width) / u128::from(self.total)) as u32
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct VolumeInfo {
    pub filesystem: &'static str,
    pub capacity: Option<Capacity>,
    pub read_only: bool,
    label: [u8; 11],
}

impl VolumeInfo {
    fn decode(record: &[u8; api::VOLUME_INFO_RECORD_SIZE], mount: u64) -> Option<Self> {
        use sunlight_ipc::vfs_rpc::file_transport as wire;
        let observed = word(record, 0);
        if observed == 0
            || (mount != 0 && observed != mount)
            || !wire::valid_volume_info(&record[8..])
        {
            return None;
        }
        let field = |offset| u32::from_le_bytes(record[offset..offset + 4].try_into().unwrap());
        Some(Self {
            filesystem: if field(20) == wire::STATFS_MINIX3 {
                "MINIX v3"
            } else if field(20) == wire::STATFS_VFAT {
                "FAT32"
            } else {
                "tmpfs"
            },
            capacity: Capacity::new(field(8), field(12), field(16)),
            read_only: record[24] == 1,
            label: record[29..40].try_into().unwrap(),
        })
    }

    fn label(&self) -> Option<&str> {
        let label = core::str::from_utf8(&self.label)
            .ok()?
            .trim_matches(['\0', ' ']);
        (!label.is_empty()).then_some(label)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct Drive {
    pub source: u64,
    pub mount: Option<u64>,
    pub path: Option<PathBuf>,
    pub protected: bool,
    pub removable: bool,
    pub name: String,
    pub info: Option<VolumeInfo>,
    access: Option<libc::volume_access::Status>,
}

impl Drive {
    pub fn permission(
        &self,
        translate: fn(&'static str, &'static str) -> &'static str,
    ) -> &'static str {
        use libc::volume_access::State;
        if self.info.is_some_and(|info| info.read_only) {
            return translate("Read-only volume", "درایو فقط خواندنی است");
        }
        if self.protected {
            return translate("Protected volume", "درایو محافظت‌شده");
        }
        match self.access.map(|status| status.state) {
            Some(State::ReadOnly) => translate("Read-only volume", "درایو فقط خواندنی است"),
            Some(State::Restricted) => translate(
                "Writable volume · No app write grant",
                "درایو قابل نوشتن؛ برنامه مجوز ندارد",
            ),
            Some(State::Uncertain) => translate("Volume quarantined", "درایو قرنطینه است"),
            _ => translate("Access unavailable", "دسترسی نامشخص است"),
        }
    }
}

fn word(record: &[u8], index: usize) -> u64 {
    u64::from_le_bytes(record[index * 8..index * 8 + 8].try_into().unwrap())
}

fn control(op: u64, value: u64, pointer: u64) -> i64 {
    (unsafe {
        libc::sys::syscall3(
            sunlight_ipc::SunlightSyscall::StorageCtl as u64,
            op,
            value,
            pointer,
        )
    }) as i64
}

fn volume_info(path: &str, mount: u64) -> Option<VolumeInfo> {
    let mut target = [0; api::TARGET_MAX];
    if path.len() >= target.len() {
        return None;
    }
    target[..path.len()].copy_from_slice(path.as_bytes());
    let mut record = [0; api::VOLUME_INFO_RECORD_SIZE];
    (control(
        api::VOLUME_INFO,
        target.as_ptr() as u64,
        record.as_mut_ptr() as u64,
    ) == 0)
        .then(|| VolumeInfo::decode(&record, mount))
        .flatten()
}

#[derive(Clone, Copy)]
struct Source {
    id: u64,
    bytes: u64,
    removable: bool,
    candidate: bool,
}

fn scan(
    metadata: bool,
    previous: &[Drive],
    mut startup: Option<&mut ScanTiming>,
) -> Result<Vec<Drive>, ()> {
    let mut sources = Vec::new();
    for index in 0..=api::MAX_DEVICES {
        let mut row = [0; api::INVENTORY_RECORD_SIZE];
        match control(api::INVENTORY, index as u64, row.as_mut_ptr() as u64) {
            0 => break,
            1 if index < api::MAX_DEVICES => {}
            _ => return Err(()),
        }
        let flags = word(&row, 4);
        let removable = flags & 16 != 0;
        let candidate = flags & 15 == 15 || (flags == 17 && word(&row, 1) == 0);
        sources.push(Source {
            id: word(&row, 0),
            bytes: word(&row, 3).checked_mul(word(&row, 7)).unwrap_or(0),
            removable,
            candidate,
        });
    }
    let mut drives = Vec::new();
    for index in 0..=api::MAX_DEVICES {
        let mut row = [0; api::MOUNT_RECORD_SIZE];
        match control(api::INVENTORY_MOUNTS, index as u64, row.as_mut_ptr() as u64) {
            0 => break,
            1 if index < api::MAX_DEVICES => {}
            _ => return Err(()),
        }
        let mount = word(&row, 0);
        let source = word(&row, 1);
        let length = usize::try_from(word(&row, 3)).map_err(|_| ())?;
        if mount == 0 || length == 0 || length >= api::TARGET_MAX {
            return Err(());
        }
        let name = core::str::from_utf8(&row[32..32 + length]).map_err(|_| ())?;
        let path = PathBuf::from_str(name)
            .filter(|path| path.as_str().starts_with('/'))
            .ok_or(())?;
        if drives
            .iter()
            .any(|drive: &Drive| drive.mount == Some(mount) || drive.path == Some(path))
        {
            return Err(());
        }
        let device = sources.iter().find(|entry| entry.id == source);
        let protected = word(&row, 2) != 0 || source == 0 || name == "/";
        let removable = device.is_some_and(|device| device.removable);
        let prior = previous
            .iter()
            .find(|drive| drive.mount == Some(mount) && drive.path == Some(path));
        let (info, access) = if metadata || prior.is_none() {
            let started = startup.as_ref().map(|_| monotonic_millis());
            let value = (
                volume_info(name, mount),
                libc::volume_access::query(name, false).filter(|status| {
                    api::service_mount_id(status.epoch, status.publication) == Some(mount)
                }),
            );
            if let (Some(timing), Some(started)) = (startup.as_deref_mut(), started) {
                timing.note_metadata(started);
            }
            value
        } else {
            (
                prior.and_then(|drive| drive.info),
                prior.and_then(|drive| drive.access),
            )
        };
        let label = match name {
            "/" => "File System".into(),
            "/state" => "System State".into(),
            "/boot" => "Boot".into(),
            _ => info
                .as_ref()
                .and_then(VolumeInfo::label)
                .map(String::from)
                .unwrap_or_else(|| {
                    volume_name(source, device.map_or(0, |device| device.bytes), removable)
                }),
        };
        drives.push(Drive {
            source,
            mount: Some(mount),
            path: Some(path),
            protected,
            removable,
            name: label,
            info,
            access,
        });
    }
    if !drives
        .iter()
        .any(|drive| drive.path == Some(PathBuf::root()))
    {
        drives.insert(
            0,
            Drive {
                source: 0,
                mount: None,
                path: Some(PathBuf::root()),
                protected: true,
                removable: false,
                name: "File System".into(),
                access: None,
                info: if metadata {
                    let started = startup.as_ref().map(|_| monotonic_millis());
                    let info = volume_info("/", 0);
                    if let (Some(timing), Some(started)) = (startup, started) {
                        timing.note_metadata(started);
                    }
                    info
                } else {
                    previous
                        .iter()
                        .find(|drive| drive.path == Some(PathBuf::root()))
                        .and_then(|drive| drive.info)
                },
            },
        );
    }
    for source in sources.into_iter().filter(|source| source.candidate) {
        if !drives.iter().any(|drive| drive.source == source.id) {
            drives.push(Drive {
                source: source.id,
                mount: None,
                path: None,
                protected: false,
                removable: source.removable,
                name: volume_name(source.id, source.bytes, source.removable),
                info: None,
                access: None,
            });
        }
    }
    Ok(drives)
}

#[derive(Default)]
struct ScanTiming {
    metadata_ms: u64,
    metadata_rows: usize,
}

impl ScanTiming {
    fn note_metadata(&mut self, started: u64) {
        self.metadata_ms += monotonic_millis().saturating_sub(started);
        self.metadata_rows += 1;
    }
}

fn volume_name(source: u64, bytes: u64, removable: bool) -> String {
    if bytes >= 1_000_000_000 {
        format!("{} GB Volume", bytes / 1_000_000_000)
    } else if bytes >= 1 << 20 {
        format!("{} MiB Volume", bytes >> 20)
    } else if removable {
        "USB Drive".into()
    } else {
        format!("Device {source}")
    }
}

struct Pending {
    pid: u64,
    output: libc::Fd,
    source: u64,
    mount: Option<u64>,
    target: PathBuf,
    navigation_generation: u64,
}

impl Pending {
    fn should_navigate(&self, state: &State) -> bool {
        self.mount.is_none() && self.navigation_generation == state.navigation_generation
    }
}

#[derive(Default)]
pub(super) struct Media {
    pub drives: Vec<Drive>,
    pub unavailable: bool,
    pub admin: bool,
    pending: Option<Pending>,
    next: u64,
    next_metadata: u64,
}

impl Drop for Media {
    fn drop(&mut self) {
        if let Some(job) = self.pending.take() {
            let _ = libc::close(job.output);
        }
    }
}

pub(super) fn has_persian(text: &str) -> bool {
    text.chars()
        .any(|ch| ('\u{0600}'..='\u{06ff}').contains(&ch))
}

pub(super) fn tr(en: &'static str, fa: &'static str) -> &'static str {
    if [b"LC_ALL" as &[u8], b"LC_MESSAGES", b"LANG"]
        .iter()
        .filter_map(|key| env::getenv(key))
        .find(|value| !value.is_empty())
        .is_some_and(|value| value.starts_with("fa"))
    {
        fa
    } else {
        en
    }
}

impl Media {
    pub fn busy(&self) -> bool {
        self.pending.is_some()
    }

    pub fn pending_source(&self, source: u64) -> bool {
        self.pending
            .as_ref()
            .is_some_and(|job| job.source == source)
    }

    pub fn containing(&self, path: &str) -> Option<&Drive> {
        self.drives
            .iter()
            .filter(|drive| {
                drive
                    .path
                    .is_some_and(|base| path_matches(path, base.as_str()))
            })
            .max_by_key(|drive| drive.path.unwrap().as_str().len())
    }
}

impl FilesApp {
    pub(super) fn draw_persian(
        &self,
        canvas: &mut Canvas,
        text: &str,
        rect: Rect,
        color: sunlight_ui::theme::Color,
    ) -> bool {

        if !has_persian(text) {
            return false;
        }
        let font = self.localized_font(15);
        let x = rect.right() - 12 - font.measure_w(text) as i32;
        font.draw_vcenter(canvas, text, x, rect.y, rect.h, color);
        true
    }

    pub(super) fn localized_font(&self, pixels: u8) -> sun_font::advanced::SizedFont<'_, 'static> {
        use sun_font::advanced::{FontCache, SizedFont};
        let fonts = self.localized_fonts.get_or_init(|| {
            core::cell::RefCell::new(
                FontCache::new(&[
                    include_bytes!("../../docs/fonts/Inter/static/Inter_18pt-Regular.ttf"),
                    include_bytes!("../../sunlight-clipman/fonts/NotoNaskhArabic-Regular.ttf"),
                ])
                .expect("bundled Files fonts"),
            )
        });
        SizedFont::new(fonts, pixels, 0).expect("Files label size")
    }

    pub(super) fn on_volume(&self) -> bool {
        self.state.view_mode == ViewMode::Directory
            && path_matches(self.state.current_path.as_str(), "/mnt")
            && !self.media.containing(self.state.current_path.as_str()).is_some_and(|drive| {
                !drive.protected && !drive.removable && drive.mount.is_some()
                    && drive.info.is_some_and(|info| info.filesystem == "MINIX v3" && !info.read_only)
            })
    }

    pub(super) fn current_removable(&self) -> Option<&Drive> {
        if self.state.view_mode != ViewMode::Directory {
            return None;
        }
        self.media
            .containing(self.state.current_path.as_str())
            .filter(|drive| drive.removable && drive.mount.is_some())
    }

    pub(super) fn disabled(&self, item: ContextMenuItem) -> bool {
        (item == ContextMenuItem::Delete && (self.on_volume() || self.state.selected_row.is_none()))
            || matches!(item, ContextMenuItem::File(FileAction::Paste)) && !self.bar.paste
            || matches!(
                item,
                ContextMenuItem::File(FileAction::Open | FileAction::Copy | FileAction::Cut)
            ) && self.state.selected_row.is_none()
            || self.on_volume()
                && matches!(item, ContextMenuItem::File(action) if action.requires_mutation())
    }

    pub(super) fn refresh_media(&mut self) -> bool {
        self.media.next_metadata = 0;
        self.poll_media(true)
    }

    pub(super) fn poll_media(&mut self, force: bool) -> bool {
        let now = monotonic_millis();
        let completed =
            self.media
                .pending
                .as_ref()
                .and_then(|job| match libc::try_waitpid(job.pid) {
                    Ok(None) => None,
                    other => Some(other.ok().flatten()),
                });
        if !force && completed.is_none() && now < self.media.next {
            return false;
        }
        let startup = self.media.next == 0;
        self.media.next = now + if self.media.busy() { 1000 } else { 4000 };
        let metadata = completed.is_some() || now >= self.media.next_metadata;
        if metadata {
            self.media.next_metadata = now + 30_000;
        }
        let prior = if self.state.view_mode == ViewMode::Directory {
            self.media
                .containing(self.state.current_path.as_str())
                .and_then(|drive| Some((drive.mount?, drive.path?)))
        } else {
            None
        };
        let mut changed = false;
        let mut timing = ScanTiming::default();
        if startup {
            files_launch_phase("storage_discovery_start");
        }
        let discovered = scan(metadata, &self.media.drives, startup.then_some(&mut timing));
        if startup {
            files_launch_phase("storage_discovery_done");
            debug_log(&format!(
                "[FILES-STARTUP] pid={} storage_metadata_ms={} storage_metadata_rows={}\n",
                sunlight_ipc::getpid(),
                timing.metadata_ms,
                timing.metadata_rows
            ));
        }
        match discovered {
            Ok(drives) => {
                changed |= self.media.unavailable || drives != self.media.drives;
                self.media.unavailable = false;
                if drives != self.media.drives {
                    self.media.drives = drives;
                }
                if let Some((mount, path)) = prior {
                    if path != PathBuf::root()
                        && !self
                            .media
                            .drives
                            .iter()
                            .any(|drive| drive.mount == Some(mount) && drive.path == Some(path))
                    {
                        self.invalidate_volume_location();
                        changed = true;
                    }
                }
            }
            Err(()) => {
                changed |= !self.media.unavailable;
                self.media.unavailable = true;
                if changed && prior.is_some_and(|(_, path)| path != PathBuf::root()) {
                    self.invalidate_volume_location();
                }
            }
        }
        if changed {
            self.sync_mounted_cards();
            self.rebuild_sidebar();
            debug_log("[FILES] storage inventory changed\n");
        }
        if let Some(exit) = completed {
            let job = self.media.pending.take().unwrap();
            let mut output = [0; 128];
            let count = if exit.is_some() {
                libc::read(job.output, &mut output).unwrap_or(0)
            } else {
                0
            };
            let _ = libc::close(job.output);
            let confirmed = !self.media.unavailable
                && if let Some(mount) = job.mount {
                    !self
                        .media
                        .drives
                        .iter()
                        .any(|drive| drive.mount == Some(mount))
                } else {
                    self.media.drives.iter().any(|drive| {
                        drive.source == job.source
                            && drive.mount.is_some()
                            && drive.path == Some(job.target)
                    })
                };
            if exit == Some(0) && confirmed {
                if job.should_navigate(&self.state) {
                    self.state.navigate_to(job.target);
                }
                self.set_status(if job.mount.is_some() {
                    "Unmounted"
                } else {
                    "Mounted"
                });
            } else {
                let diagnostic = core::str::from_utf8(&output[..count]).unwrap_or("");
                let message = match diagnostic.trim().strip_prefix("storagectl: error ") {
                    Some("-16") => "Volume is busy. Close files using it and try again.",
                    Some("-1" | "-13") => "Storage operation denied.",
                    Some("-17" | "-116" | "-2") => "Volume changed. Refresh and try again.",
                    Some("-95" | "-22") => "Unsupported or invalid filesystem.",
                    Some("-5") => "Storage I/O error. Check the device and try again.",
                    _ => "Storage operation could not be confirmed.",
                };
                self.set_status_error(message);
            }
            changed = true;
        }
        changed
    }

    fn invalidate_volume_location(&mut self) {
        self.state.entry_count = 0;
        self.state.entries.clear();
        self.state.show_home();
        self.context_menu = None;
        self.properties = None;
        self.filename_tooltip = None;
        self.reset_row_click_state();
        self.thumbnails.directory_changed();
        self.thumbnails.request(None);
        self.set_status_error("Volume unavailable. Returned to Home.");
    }

    pub(super) fn start_storage(&mut self, drive_index: usize, unmount: bool) -> bool {
        if self.media.busy() || self.media.unavailable || !self.media.admin {
            return false;
        }
        let Some(drive) = self.media.drives.get(drive_index) else {
            return false;
        };
        if drive.protected || unmount != drive.mount.is_some() {
            return false;
        }
        let source = drive.source;
        let mount = drive.mount;
        let id = format!("{}", mount.unwrap_or(source));
        let target = if let Some(path) = drive.path {
            path
        } else {
            if self
                .media
                .drives
                .iter()
                .any(|entry| entry.path.is_some_and(|path| path.as_str() == "/mnt"))
            {
                self.set_status_error("The /mnt location is occupied. Unmount that volume first.");
                return true;
            }
            PathBuf::from_str(api::AUTOMATIC_MNT_TARGET).unwrap()
        };
        let Ok((output, writer)) = libc::pipe() else {
            self.set_status_error("Cannot open storage operation output.");
            return true;
        };
        let result = if unmount {
            libc::spawn(
                b"/bin/storagectl",
                &[b"storagectl", b"unmount", id.as_bytes()],
                Some(writer),
            )
        } else {
            libc::spawn(
                b"/bin/storagectl",
                &[
                    b"storagectl",
                    b"mount",
                    id.as_bytes(),
                    target.as_str().as_bytes(),
                ],
                Some(writer),
            )
        };
        let _ = libc::close(writer);
        match result {
            Ok(pid) => {
                self.media.pending = Some(Pending {
                    pid,
                    output,
                    source,
                    mount,
                    target,
                    navigation_generation: self.state.navigation_generation,
                });
                self.set_status(if unmount {
                    "Unmounting…"
                } else {
                    "Mounting…"
                });
            }
            Err(_) => {
                let _ = libc::close(output);
                self.set_status_error("Cannot start storagectl.");
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pending_mount_does_not_navigate_after_round_trip() {
        let mut state = State::new();
        let job = Pending {
            pid: 1,
            output: libc::Fd(0),
            source: 2,
            mount: None,
            target: PathBuf::from_str("/mnt").unwrap(),
            navigation_generation: state.navigation_generation,
        };
        let home = state.current_path;
        assert!(job.should_navigate(&state));
        state.show_volumes();
        state.show_home();
        assert_eq!(state.current_path, home);
        assert!(state.view_mode == ViewMode::Home);
        assert!(!job.should_navigate(&state));
    }

    #[test]
    fn capacity_is_incarnation_bound_and_handles_large_volumes() {
        let mut record = [0; api::VOLUME_INFO_RECORD_SIZE];
        record[..8].copy_from_slice(&9u64.to_le_bytes());
        for (slot, field) in record[8..]
            .chunks_exact_mut(4)
            .zip([4096u32, u32::MAX, 1, 0x4d44])
        {
            slot.copy_from_slice(&field.to_le_bytes());
        }
        record[24] = 1;
        record[29..].copy_from_slice(b"MEDIA LABEL");
        assert!(VolumeInfo::decode(&record, 10).is_none());
        let info = VolumeInfo::decode(&record, 9).unwrap();
        assert_eq!(info.label(), Some("MEDIA LABEL"));
        assert!(info.read_only);
        let capacity = info.capacity.unwrap();
        assert_eq!(capacity.total, (u32::MAX as u64) * 4096);
        assert_eq!(capacity.proportion(100), 99);
        record[8..20].fill(0);
        let info = VolumeInfo::decode(&record, 9).unwrap();
        assert!(info.capacity.is_none());
        record[29] = b'\n';
        assert!(VolumeInfo::decode(&record, 9).is_none());
    }
}
