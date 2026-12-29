//! Document-owned video. No script, timer, file or window authority.
#[cfg(feature = "js-dom-fixture")]
mod fixture;
mod http;
#[cfg(all(test, target_os = "linux"))]
mod tests;
use golden_fish::Document;
use rappid_rabbit::{
    content_shield::{FilterListManager, ShieldStats},
    render::DocumentRenderState,
    resources::discovery::resolve_url,
};
use std::{cell::Cell, collections::BTreeMap, sync::Arc, time::Instant};
use sunlight_http::ParsedUrl;
use sunlight_ui::{
    widgets::{
        document_canvas::{draw_raster_image, ReplacedPainter},
        RenderObject, RenderObjectKind,
    },
    Canvas, Color, Rect,
};
use sunlight_ui_media::{Command, Controller, MediaView, Source, State};

use rappid_rabbit::document_canvas::F_UI;
use rappid_rabbit::resources::discovery::supported_video_type as supported;
use sunlight_ui::{UiSymbol, VecText};

fn candidate(dom: &Document, id: usize, base: &ParsedUrl) -> Option<ParsedUrl> {
    let resolve = |raw: &str| {
        if raw.len() > 2048
            || !raw.bytes().all(|b| b.is_ascii_graphic())
            || raw.contains(['@', '\\'])
        {
            return None;
        }
        let url = ParsedUrl::parse(&resolve_url(base, raw).ok()?).ok()?;
        super::meta_refresh::same_origin(base, &url).then_some(url)
    };
    if let Some(raw) = dom.get_attribute(id, "src") {
        return resolve(raw);
    }
    dom.children(id).iter().find_map(|&node| {
        if !dom.tag_name(node)?.eq_ignore_ascii_case("source")
            || dom
                .get_attribute(node, "type")
                .is_some_and(|ty| !ty.is_empty() && !supported(ty))
        {
            return None;
        }
        resolve(dom.get_attribute(node, "src")?)
    })
}

// Limit simultaneously retained workers, decoder leases and range windows.
const MAX_VIDEOS: usize = 4;

#[derive(Default)]
pub(super) struct Videos {
    version: Option<(u64, u64, u64)>,
    elements: BTreeMap<usize, Element>,
    focus: Option<usize>,
}

struct Element {
    session: Option<sunlight_ui_media::VideoSessionLink>,
    url: Option<String>,
    controls: bool,
    pending: Option<http::Request>,
    player: Controller,
    play_requested: bool,
    painted: Cell<u64>,
    last_frame: Cell<u64>,
    started: Option<Instant>,
}

impl Drop for Videos {
    fn drop(&mut self) {
        // Signal every worker before joining the first in-flight request.
        self.clear()
    }
}

impl Videos {
    pub fn sync(
        &mut self,
        state: &DocumentRenderState,
        shield: &FilterListManager,
        stats: &Arc<ShieldStats>,
    ) {
        let key = (state.document_id, state.dom_revision, shield.revision);
        if self.version == Some(key) {
            return;
        }
        if self
            .version
            .is_some_and(|(doc, _, revision)| doc != key.0 || revision != key.2)
        {
            self.clear()
        }
        self.version = Some(key);
        let mut old = std::mem::take(&mut self.elements);
        let dom = &state.dom;
        let base = ParsedUrl::parse(&state.final_url).ok();
        let mut policy = None;
        for id in 0..dom.node_count() {
            if !dom
                .tag_name(id)
                .is_some_and(|s| s.eq_ignore_ascii_case("video"))
                || !dom.is_connected(id)
            {
                continue;
            }
            let selected = base.as_ref().and_then(|b| candidate(dom, id, b));
            let url = selected.as_ref().map(rappid_rabbit::format_url);
            let controls = dom.get_attribute(id, "controls").is_some();
            let element = if let Some(mut existing) = old.remove(&id).filter(|e| e.url == url) {
                if existing.controls && !controls {
                    existing.session = None;
                    existing.play_requested = false;
                    let _ = existing.player.command(Command::Pause);
                }
                existing.controls = controls;
                existing
            } else {
                let pending = selected.map(|url| http::Request {
                    document: state.final_url.clone(),
                    url,
                    shield: policy
                        .get_or_insert_with(|| Arc::new(shield.clone()))
                        .clone(),
                    stats: stats.clone(),
                });
                let mut element = Element {
                    session: None,
                    url,
                    controls,
                    pending,
                    player: Controller::default(),
                    play_requested: false,
                    painted: Cell::new(0),
                    last_frame: Cell::new(0),
                    started: None,
                };
                if controls
                    && !dom
                        .get_attribute(id, "preload")
                        .is_some_and(|p| p.eq_ignore_ascii_case("none"))
                {
                    element.load();
                }
                element
            };
            self.elements.insert(id, element);
            if self.elements.len() == MAX_VIDEOS {
                break;
            }
        }
        self.focus = self
            .focus
            .filter(|id| self.elements.get(id).is_some_and(|e| e.controls));
    }
    pub fn clear(&mut self) {
        for e in self.elements.values_mut() {
            e.player.cancel()
        }
        self.elements.clear();
        self.version = None;
        self.focus = None;
    }
    pub fn background(&mut self) {
        for e in self.elements.values_mut() {
            if e.play_requested || e.player.snapshot().state == State::Playing {
                e.play_requested = false;
                let _ = e.player.command(Command::Pause);
            }
        }
    }
    pub fn active(&self) -> bool {
        self.elements.values().any(|e| {
            e.play_requested || matches!(e.player.snapshot().state, State::Loading | State::Playing)
        })
    }
    pub fn poll(&mut self) -> bool {
        self.poll_tab(true)
    }
    pub fn poll_tab(&mut self, foreground:bool) -> bool {
        let mut changed = false;
        for (&id, e) in &mut self.elements {
            let before = e.player.snapshot().state;
            let advanced=e.player.poll();
            if let Some(link)=&mut e.session {
                if let Some(command)=link.sync(e.player.snapshot(),foreground) {
                    if command==Command::Play {e.play()} else {
                        e.play_requested=false;
                        let _=e.player.command(command);
                    }
                    changed=true;
                }
            }
            if !advanced {
                continue;
            }
            changed = true;
            let state = e.player.snapshot().state;
            if state == State::Ready && e.play_requested {
                e.play()
            }
            if matches!(state, State::Error | State::Ended | State::Paused) {
                e.play_requested = false
            }
            if state != before {
                let s = e.player.snapshot();
                let elapsed = e.started.map_or(0, |t| t.elapsed().as_millis());
                rappid_rabbit::debug_log(&format!(
                    "[VIDEO] node={id} {state:?} position={} duration={:?} elapsed_ms={elapsed} {:?} painted={} error={:?}",
                    s.position_ms, s.duration_ms, s.video_counts, e.painted.get(), s.error
                ));
            }
        }
        changed
    }
    pub fn click(&mut self, id: Option<usize>) -> bool {
        self.focus = id.filter(|id| self.elements.get(id).is_some_and(|e| e.controls));
        self.toggle()
    }
    pub fn toggle(&mut self) -> bool {
        let Some(e) = self.focus.and_then(|id| self.elements.get_mut(&id)) else {
            return false;
        };
        match e.player.snapshot().state {
            State::Playing => {
                e.play_requested = false;
                let _ = e.player.command(Command::Pause);
            }
            State::Idle | State::Loading => {
                e.play_requested = true;
                e.load();
            }
            State::Ready | State::Paused | State::Ended => e.play(),
            State::Error => {}
        }
        true
    }
}

impl Element {
    fn load(&mut self) {
        if let Some(request) = self.pending.take() {
            if self
                .player
                .load(Source::video(move |token| {
                    http::Cursor::open(request.clone(), token)
                }))
                .is_err()
            {
                self.play_requested = false;
            }
        } else if self.url.is_none() {
            self.play_requested = false
        }
    }
    fn play(&mut self) {
        let state = self.player.snapshot().state;
        self.play_requested = self.player.command(Command::Play).is_ok();
        if self.play_requested && self.session.is_none() {
            self.session=Some(sunlight_ui_media::VideoSessionLink::browser());
        }
        if self.play_requested && state != State::Paused {
            self.started = Some(Instant::now());
            if state == State::Ended {
                self.painted.set(0);
                self.last_frame
                    .set(self.player.snapshot().video_counts.published)
            }
        }
    }
}

fn time(ms: u64) -> String {
    format!("{}:{:02}", ms / 60000, ms / 1000 % 60)
}

impl ReplacedPainter for Videos {
    fn paint(&self, c: &mut Canvas, object: &RenderObject, bounds: Rect, clip: Rect) -> bool {
        let Some(e) = self.elements.get(&(object.owner_node_id.0 as usize)) else {
            return false;
        };
        let s = e.player.snapshot();
        c.fill_rect(clip, Color::rgb(10, 13, 18));
        if let (
            RenderObjectKind::Image { image, .. },
            State::Idle | State::Loading | State::Ready,
        ) = (&object.kind, s.state)
        {
            draw_raster_image(c, clip, bounds, image);
        } else if s.picture.is_some() {
            MediaView::default().draw(c, bounds, clip, s, None);
            if e.last_frame.replace(s.video_counts.published) != s.video_counts.published {
                e.painted.set(e.painted.get() + 1);
            }
        }
        let error = e.url.is_none() || s.state == State::Error;
        if !e.controls && !error {
            return true;
        }
        let action = if error {
            "Video unavailable"
        } else {
            match s.state {
                State::Playing => "Pause",
                State::Loading => "Loading",
                State::Ended => "Replay",
                _ => "Play",
            }
        };
        let h = bounds.h.min(30);
        let bar = Rect::new(bounds.x, bounds.bottom() - h as i32, bounds.w, h);
        if let Some(part) = bar.intersect(clip) {
            c.fill_rect(part, Color::rgb(26, 32, 42));
            let timing = format!(
                "{} / {}",
                time(s.position_ms),
                s.duration_ms.map(time).unwrap_or("--:--".into())
            );
            let fg = Color::rgb(245, 248, 255);
            let mut sub = c.sub_canvas(part);
            let x = bar.x - part.x;
            let y = bar.y - part.y;
            let symbol = !error && bar.w >= 38 && h >= 20;
            if symbol {
                sub.draw_ui_symbol_centered(
                    Rect::new(x + 6, y, 24, h),
                    if s.state == State::Playing {
                        UiSymbol::Pause
                    } else {
                        UiSymbol::Play
                    },
                    fg,
                );
            }
            let left = if symbol { 36 } else { 8 };
            let min = left + F_UI.measure_w(action) + 10;
            if bar.w >= min {
                F_UI.draw_vcenter(&mut sub, action, x + left as i32, y, h, fg);
            }
            let width = F_UI.measure_w(&timing);
            if !error && bar.w >= min + width + 12 {
                F_UI.draw_vcenter(&mut sub, &timing, x + (bar.w - width - 12) as i32, y, h, fg);
            }
        }
        true
    }
}
