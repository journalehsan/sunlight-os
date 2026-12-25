use super::*;
use std::thread::{Builder, JoinHandle};
use sunlight_wallpaper::read_file_bytes;

fn original(path: &str) -> Option<RgbaImage> {
    let bytes = read_file_bytes(path.as_bytes(), 8 * 1024 * 1024)?;
    decode_simg(&bytes).ok()
}

fn tile(item: &WallpaperEntry) -> Option<RgbaImage> {
    if let Some(path) = &item.thumbnail_path {
        let bytes = read_file_bytes(path.as_bytes(), 64 * 1024)?;
        if sunlight_ui::image::inspect_image_dimensions(&bytes).ok()? != (144, 90) {
            return None;
        }
        return decode_simg(&bytes).ok();
    }
    Some(sunlight_ui::image::scale_fit(
        &original(&item.preview_path)?,
        144,
        90,
    ))
}

enum Output {
    Bing(bing::Action, bing::Result<bing::Library>, u64),
    List(u64, Vec<WallpaperEntry>),
    Tile(u64, usize, Option<RgbaImage>),
    Preview(u64, Option<RgbaImage>),
    Applied(Result<DesktopConfig, &'static str>),
}

#[derive(Default)]
pub struct Gallery {
    pub bing: bing::Bing,
    select_slot: bool,
    pub tiles: Vec<Option<RgbaImage>>,
    pub attempted: Vec<bool>,
    worker: Option<JoinHandle<Output>>,
    epoch: u64,
    selection: u64,
    scan: bool,
    preview: bool,
    last_progress: u64,
    pub applying: bool,
    apply: Option<DesktopConfig>,
}

impl Gallery {
    pub fn busy(&self) -> bool {
        self.worker.is_some()
            || self.scan
            || self.preview
            || self.applying
            || self.bing.pending.is_some()
    }
    fn invalidate(&mut self) {
        self.epoch = self.epoch.wrapping_add(1);
        self.selection = self.selection.wrapping_add(1);
        self.preview = false;
        self.select_slot = false;
    }
    fn finish_bing(
        &mut self,
        action: bing::Action,
        result: bing::Result<bing::Library>,
        selection: u64,
        page: Page,
    ) -> bool {
        if !self.bing.finish(action, result)
            || page != Page::Wallpaper
            || !matches!(action, bing::Action::Add | bing::Action::Keep)
        {
            return false;
        }
        self.select_slot = action == bing::Action::Add && self.selection == selection;
        self.scan = true;
        self.epoch = self.epoch.wrapping_add(1);
        true
    }
    fn accepts(&self, selection: u64, page: Page) -> bool {
        page == Page::Wallpaper && selection == self.selection
    }
}

fn apply(config: DesktopConfig) -> Result<DesktopConfig, &'static str> {
    if original(&config.wallpaper).is_none() {
        return Err("Cannot open this wallpaper. Choose another image.");
    }
    save_desktop_config(&config).map_err(|_| "Config write failed")?;
    use sunlight_wallpaper::{CONFIG_CHANGED, CONFIG_CHANGED_ENDPOINT};
    if let Some(cap) = nameserver_lookup_timeout(CONFIG_CHANGED_ENDPOINT, 25) {
        let _ = ipc_call_timeout(cap, IpcMsg::with_label(CONFIG_CHANGED), 25);
    }
    Ok(config)
}

impl ControlPanelApp {
    pub fn refresh_wallpaper_list(&mut self) {
        self.gallery.invalidate();
        self.gallery.scan = true;
        if self.gallery.bing.running.is_none() && self.gallery.bing.pending.is_none() {
            self.gallery.bing.pending = Some(bing::Action::Restore);
        }
        self.wallpaper_pending_item = None;
    }

    pub fn select_wallpaper(&mut self, index: usize) {
        if index >= self.wallpaper_items.len() {
            return;
        }
        self.gallery.select_slot = false;
        self.wallpaper_selected = index;
        self.gallery.selection = self.gallery.selection.wrapping_add(1);
        self.wallpaper_preview = self.gallery.tiles.get(index).cloned().flatten();
        self.gallery.preview = true;
    }

    pub fn apply_wallpaper(&mut self) {
        if !self.wallpaper_pending() {
            return;
        }
        let mut config = self.wallpaper_config.clone();
        config.wallpaper = self.wallpaper_items[self.wallpaper_selected]
            .apply_path
            .clone();
        config.bing = false;
        self.gallery.apply = Some(config);
        self.gallery.applying = true;
        self.set_wallpaper_status("Applying wallpaper…");
    }

    fn receive(&mut self, output: Output) {
        match output {
            Output::Bing(action, result, selection) => {
                if self
                    .gallery
                    .finish_bing(action, result, selection, self.page)
                {
                    self.set_wallpaper_status(if action == bing::Action::Keep {
                        "Saved to My Wallpapers"
                    } else {
                        "Added. Press Apply to change your desktop."
                    });
                }
            }
            Output::List(epoch, items)
                if self.page == Page::Wallpaper && epoch == self.gallery.epoch =>
            {
                let selected = self
                    .wallpaper_items
                    .get(self.wallpaper_selected)
                    .map(|item| &item.apply_path);
                let index = core::mem::take(&mut self.gallery.select_slot)
                    .then(|| {
                        items.iter().position(|item| {
                            item.source == sunlight_wallpaper::WallpaperSource::Bing
                        })
                    })
                    .flatten()
                    .or_else(|| {
                        items
                            .iter()
                            .position(|item| Some(&item.apply_path) == selected)
                    })
                    .or_else(|| items.iter().position(|item| item.selected))
                    .unwrap_or(0);
                self.gallery.tiles = vec![None; items.len()];
                self.gallery.attempted = vec![false; items.len()];
                self.wallpaper_items = items;
                self.wallpaper_preview = None;
                self.select_wallpaper(index);
                if self.bing_focused() {
                    self.nav.scroll = (self.bing_y() as u32).saturating_sub(self.nav.height / 2);
                }
            }
            Output::Tile(epoch, index, image)
                if self.page == Page::Wallpaper && epoch == self.gallery.epoch =>
            {
                if index == self.wallpaper_selected && self.wallpaper_preview.is_none() {
                    self.wallpaper_preview = image.clone();
                }
                self.gallery.tiles[index] = image;
            }
            Output::Preview(selection, image) if self.gallery.accepts(selection, self.page) => {
                if image.is_some() {
                    self.wallpaper_preview = image;
                }
            }
            Output::Applied(result) => {
                self.gallery.applying = false;
                match result {
                    Ok(config) => {
                        for item in &mut self.wallpaper_items {
                            item.selected = item.apply_path == config.wallpaper;
                        }
                        self.wallpaper_config.wallpaper = config.wallpaper.clone();
                        self.saved_wallpaper = config;
                        self.set_wallpaper_status("Wallpaper applied");
                        let _ = show_notification(
                            NotificationKind::Info,
                            "Control Panel",
                            "Wallpaper applied",
                            3000,
                        );
                    }
                    Err(message) => self.set_wallpaper_status(message),
                }
            }
            _ => {}
        }
    }

    pub fn gallery_tick(&mut self) -> bool {
        let mut redraw = false;
        if let Some(worker) = &self.gallery.worker {
            if !worker.is_finished() {
                if self.page == Page::Wallpaper
                    && self.gallery.bing.running == Some(bing::Action::Download)
                {
                    let now = monotonic_millis() / 200;
                    return core::mem::replace(&mut self.gallery.last_progress, now) != now;
                }
                return false;
            }
            if let Ok(output) = self.gallery.worker.take().unwrap().join() {
                self.receive(output);
            }
            redraw = true;
        }
        let state = &mut self.gallery;
        let epoch = state.epoch;
        let job: Box<dyn FnOnce() -> Output + Send> = if let Some(config) = state.apply.take() {
            Box::new(move || Output::Applied(apply(config)))
        } else if let Some(action) = state.bing.pending.take() {
            state.bing.running = Some(action);
            let progress = state.bing.progress.clone();
            let selection = state.selection;
            Box::new(move || Output::Bing(action, bing::execute(action, &progress), selection))
        } else if self.page != Page::Wallpaper {
            return redraw;
        } else if core::mem::take(&mut state.scan) {
            let active = self.saved_wallpaper.wallpaper.clone();
            Box::new(move || Output::List(epoch, bing::list(&active)))
        } else {
            let top = self.nav.scroll;
            let bottom = top + self.nav.height;
            let visible = state
                .attempted
                .iter()
                .enumerate()
                .position(|(index, tried)| {
                    let row = 238 + (index / 4) as u32 * 88;
                    !tried && row < bottom && row + 80 > top
                });
            if let Some(index) = visible {
                state.attempted[index] = true;
                let item = self.wallpaper_items[index].clone();
                Box::new(move || Output::Tile(epoch, index, tile(&item)))
            } else if core::mem::take(&mut state.preview) && !self.wallpaper_items.is_empty() {
                let selection = state.selection;
                let path = self.wallpaper_items[self.wallpaper_selected]
                    .preview_path
                    .clone();
                Box::new(move || {
                    Output::Preview(
                        selection,
                        original(&path).map(|img| sunlight_ui::image::scale_fit(&img, 480, 270)),
                    )
                })
            } else {
                return redraw;
            }
        };
        state.worker = Builder::new().stack_size(512 * 1024).spawn(job).ok();
        if state.worker.is_none() {
            state.applying = false;
            state.bing.running = None;
            self.set_wallpaper_status("Worker unavailable. Refresh to retry.");
            return true;
        }
        redraw
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn download_and_add_only_queue_selection() {
        let mut gallery = Gallery::default();
        let ready = bing::Library::decode(br#"["Lake",null]"#);
        assert!(!gallery.finish_bing(bing::Action::Download, ready, 0, Page::Wallpaper));
        assert!(
            !gallery.scan && !gallery.select_slot && gallery.apply.is_none() && !gallery.applying
        );
        let added = bing::Library::decode(br#"["Lake","Lake"]"#);
        assert!(gallery.finish_bing(bing::Action::Add, added, 0, Page::Wallpaper));
        assert!(
            gallery.scan && gallery.select_slot && gallery.apply.is_none() && !gallery.applying
        );
        gallery.invalidate();
        assert!(!gallery.select_slot);
    }

    #[test]
    fn stale_preview_after_reselection_or_navigation() {
        let mut gallery = Gallery::default();
        let first = gallery.selection;
        gallery.selection += 1;
        assert!(!gallery.accepts(first, Page::Wallpaper));
        let current = gallery.selection;
        assert!(gallery.accepts(current, Page::Wallpaper));
        assert!(!gallery.accepts(current, Page::Grid));
        gallery.invalidate();
        assert!(!gallery.accepts(current, Page::Wallpaper));
    }
}
