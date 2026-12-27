//! Chrome and page interaction adapters for the single retained document.
use super::*;

impl RabbitApp {
    pub(super) fn find_bar_rect(&self) -> Rect {
        Rect::new(
            self.content_rect().x,
            self.top_bar_rect().bottom(),
            self.content_rect().w,
            FIND_BAR_H,
        )
    }

    pub(super) fn menu_rect(&self) -> Rect {
        let w = 250u32.min(self.client_bounds.w.saturating_sub(12));
        let h = 9 * 30 + 16;
        Rect::new(
            (self.menu_button_rect().right() - w as i32).max(6),
            self.menu_button_rect().bottom() + 4,
            w,
            h.min(
                self.client_bounds
                    .h
                    .saturating_sub(self.menu_button_rect().bottom() as u32 + 8),
            ),
        )
    }

    #[cfg(feature = "dom")]
    pub(super) fn recompute_find(&mut self) {
        let query = self.find_field.value().trim().to_ascii_lowercase();
        self.find_total = 0;
        if query.is_empty() {
            self.find_current = 0;
            return;
        }
        let Some(state) = self.render_state.as_ref() else {
            return;
        };
        for object in &state.current_scene.objects {
            if let RenderObjectKind::Text { text, .. } = &object.kind {
                let hay = text.to_ascii_lowercase();
                let mut from = 0;
                while let Some(pos) = hay[from..].find(&query) {
                    self.find_total = self.find_total.saturating_add(1);
                    from = from.saturating_add(pos + query.len());
                    if from >= hay.len() {
                        break;
                    }
                }
            }
        }
        if self.find_total == 0 {
            self.find_current = 0;
        } else {
            self.find_current = self.find_current.min(self.find_total - 1);
        }
    }

    #[cfg(not(feature = "dom"))]
    fn recompute_find(&mut self) {
        self.find_total = 0;
        self.find_current = 0;
    }

    pub(super) fn open_find(&mut self) {
        self.menu_open = false;
        self.find_return_focus = self.focus;
        self.find_open = true;
        self.find_field.active = true;
        self.focus = FocusPane::Render;
        self.recompute_find();
    }

    pub(super) fn close_find(&mut self) {
        self.find_open = false;
        self.find_field.active = false;
        self.find_field.clear();
        self.find_total = 0;
        self.find_current = 0;
        self.focus = self.find_return_focus;
    }

    pub(super) fn find_step(&mut self, delta: isize) {
        self.recompute_find();
        if self.find_total == 0 {
            return;
        }
        let n = self.find_total as isize;
        self.find_current = ((self.find_current as isize + delta).rem_euclid(n)) as usize;
        #[cfg(feature = "dom")]
        if let Some(bounds) = self.find_match_bounds(self.find_current) {
            self.document_scroll.ensure_visible(bounds.y, bounds.h);
        }
    }

    #[cfg(feature = "dom")]
    fn find_match_bounds(&self, target: usize) -> Option<Rect> {
        let query = self.find_field.value().trim().to_ascii_lowercase();
        if query.is_empty() {
            return None;
        }
        let state = self.render_state.as_ref()?;
        let mut index = 0;
        for object in &state.current_scene.objects {
            let RenderObjectKind::Text { text, .. } = &object.kind else {
                continue;
            };
            let hay = text.to_ascii_lowercase();
            let mut from = 0;
            while let Some(pos) = hay[from..].find(&query) {
                if index == target {
                    return Some(object.bounds);
                }
                index = index.saturating_add(1);
                from = from.saturating_add(pos + query.len());
                if from >= hay.len() {
                    break;
                }
            }
        }
        None
    }

    pub(super) fn draw_find_bar(&mut self, canvas: &mut Canvas, theme: &Theme) {
        if !self.find_open {
            return;
        }
        let rect = self.find_bar_rect();
        canvas.fill_rect(rect, theme.panel);
        canvas.hbar(rect.x, rect.bottom() - 1, rect.w, 1, theme.border);
        let field = Rect::new(
            rect.x + 8,
            rect.y + 6,
            rect.w.min(360).saturating_sub(16),
            30,
        );
        self.find_field
            .draw(canvas, theme, field, "Find in page", Some(&F_UI));
        let status = if self.find_total == 0 {
            "No matches".into()
        } else {
            format!("{} of {}", self.find_current + 1, self.find_total)
        };
        Label::new(Rect::new(field.right() + 8, field.y, 100, field.h), &status)
            .with_font(&F_SMALL)
            .draw(canvas, theme);
        for (idx, label) in [(0, "↑"), (1, "↓"), (2, "×")] {
            let r = Rect::new(rect.right() - 96 + idx * 30, rect.y + 6, 26, 30);
            Label::new(r, label).with_font(&F_UI).draw(canvas, theme);
        }
    }

    pub(super) fn draw_find_highlights(&mut self, canvas: &mut Canvas, theme: &Theme) {
        #[cfg(feature = "dom")]
        if self.find_open && !self.find_field.value().trim().is_empty() {
            let query = self.find_field.value().trim().to_ascii_lowercase();
            let scroll = self.document_scroll.offset_y;
            let document_rect = self.document_rect();
            if let Some(state) = self.render_state.as_ref() {
                for object in &state.current_scene.objects {
                    if let RenderObjectKind::Text { text, .. } = &object.kind {
                        if text.to_ascii_lowercase().contains(&query) {
                            let r = Rect::new(
                                document_rect.x + object.bounds.x,
                                document_rect.y + object.bounds.y - scroll,
                                object.bounds.w.max(3),
                                object.bounds.h.max(3),
                            );
                            if r.bottom() > document_rect.y && r.y < document_rect.bottom() {
                                canvas.fill_rect(r, Color::rgba(255, 191, 0, 72));
                            }
                        }
                    }
                }
            }
        }
        let _ = theme;
    }

    pub(super) fn draw_menu(&mut self, canvas: &mut Canvas, theme: &Theme) {
        if !self.menu_open {
            return;
        }
        let rect = self.menu_rect();
        canvas.fill_rounded_rect(rect, 8, theme.panel);
        canvas.stroke_rounded_rect(rect, 8, 1, theme.border);
        let items = [
            String::from("New tab"),
            String::from("Find in page"),
            String::from("Zoom out"),
            String::from("Zoom in"),
            format!("Reset zoom ({}%)", self.zoom_percent),
            String::from("Downloads (unavailable)"),
            String::from("Settings (unavailable)"),
            String::from("About Rapid Rabbit (unavailable)"),
            String::from("Close window"),
        ];
        for (i, label) in items.iter().enumerate() {
            let y = rect.y + 8 + i as i32 * 30;
            let row = Rect::new(rect.x + 8, y, rect.w.saturating_sub(16), 26);
            if i == self.menu_focus {
                canvas.fill_rounded_rect(row, 4, theme.chrome.control_hover);
            }
            let label = Label::new(
                Rect::new(row.x + 10, row.y, row.w.saturating_sub(20), row.h),
                label,
            )
            .with_font(&F_UI);
            if i >= 5 && i < 8 {
                label.dim().draw(canvas, theme);
            } else {
                label.draw(canvas, theme);
            }
        }
    }

    pub(super) fn document_rect(&mut self) -> Rect {
        let panel = self.source_panel_rect();
        // Reserve a stable gutter even while the page fits. Late image layout
        // cannot toggle the layout width and cause a second reflow or cover links.
        Rect::new(
            panel.x,
            panel.y,
            panel.w.saturating_sub(SCROLLBAR_WIDTH),
            panel.h,
        )
    }

    pub(super) fn sync_document_scroll(&mut self) {
        let viewport = self.document_rect().size();
        #[cfg(feature = "dom")]
        let content = self
            .render_state
            .as_ref()
            .map(|s| s.current_scene.content_size)
            .unwrap_or_default();
        #[cfg(not(feature = "dom"))]
        let content = Size::default();
        self.document_scroll
            .set_geometry(viewport.w, viewport.h, content.w, content.h);
        if !self.document_scroll.can_scroll_y() {
            self.document_scroll.end_drag();
        }
    }

    pub(super) fn draw_document_scrollbar(&mut self, canvas: &mut Canvas, theme: &Theme) {
        let region = self.source_panel_rect();
        let track = self.document_scroll.track_rect(region);
        canvas.fill_rect(track, theme.panel);
        draw_scrollbar(
            canvas,
            theme,
            region,
            &self.document_scroll,
            ScrollPolicy::Auto,
        );
    }

    pub(super) fn handle_document_scroll(&mut self, event: Event) -> bool {
        // A release produces a separate Click in the native event loop. Consume
        // it even when a drag ended outside the track, so it cannot activate a link.
        if matches!(event, Event::Click { .. }) && self.suppress_scroll_click {
            self.suppress_scroll_click = false;
            self.document_scroll.end_drag();
            return true;
        }
        if self.document_view != DocumentView::Render {
            return false;
        }
        let region = self.source_panel_rect();
        let track = self.document_scroll.track_rect(region);
        match event {
            Event::MouseWheel { x, y, delta } if region.contains(Point::new(x, y)) => {
                // No layout invalidation: presentation and resource priority read
                // this same offset on their next tick.
                self.document_scroll.scroll_by_wheel(delta, 48)
            }
            Event::MouseDown { x, y, button: 0 }
                if self.document_scroll.can_scroll_y()
                    && region.contains(Point::new(x, y))
                    && track.contains(Point::new(x, y)) =>
            {
                self.suppress_scroll_click = true;
                self.url_input.active = false;
                self.focus = FocusPane::Render;
                if self
                    .document_scroll
                    .thumb_rect(track)
                    .is_some_and(|thumb| thumb.contains(Point::new(x, y)))
                {
                    self.document_scroll.start_drag(track, y);
                } else {
                    self.document_scroll.handle_track_click(track, y);
                }
                true
            }
            Event::Click { x, y }
                if self.document_scroll.can_scroll_y()
                    && region.contains(Point::new(x, y))
                    && track.contains(Point::new(x, y)) =>
            {
                self.document_scroll.handle_track_click(track, y);
                true
            }
            Event::MouseMove { y, .. } if self.document_scroll.dragging => {
                self.document_scroll.update_drag(track, y);
                true
            }
            Event::MouseUp { button: 0, .. } if self.document_scroll.dragging => {
                self.document_scroll.end_drag();
                true
            }
            _ => false,
        }
    }

    pub(super) fn cursor_at(&mut self, point: Point) -> CursorShape {
        if self.shield_settings_open || self.shield_reflow_pending {
            return CursorShape::Pointer;
        }
        if self.url_input.context_menu_open() {
            return CursorShape::Pointer;
        }
        if self.document_scroll.dragging {
            return CursorShape::ResizeVertical;
        }
        if self.url_text_rect().contains(point) {
            return CursorShape::Text;
        }
        if self.devtools_button_rect().contains(point)
            || self.layout.shield.contains(point)
            || self.view_button_rect().contains(point)
            || (!self.navigation_draining && self.url_action_rect().contains(point))
        {
            return CursorShape::Hand;
        }
        let layout = self.developer_panel_layout();
        if layout
            .resize_handle_rect
            .is_some_and(|rect| rect.contains(point))
        {
            return CursorShape::ResizeVertical;
        }
        if self.document_view != DocumentView::Render {
            return CursorShape::Pointer;
        }
        if self.document_scroll.can_scroll_y()
            && self
                .document_scroll
                .thumb_rect(self.document_scroll.track_rect(layout.main_rect))
                .is_some_and(|rect| rect.contains(point))
        {
            return CursorShape::ResizeVertical;
        }
        #[cfg(feature = "dom")]
        {
            let target = self.document_canvas().hit_test(point).map(|object| {
                (
                    object.owner_node_id,
                    match object.interaction {
                        Some(RenderInteraction::Control { owner_node_id }) => Some(owner_node_id),
                        _ => None,
                    },
                    matches!(object.interaction, Some(RenderInteraction::Link { .. })),
                )
            });
            let Some((owner, control, link)) = target else {
                return CursorShape::Pointer;
            };
            let Some(state) = self.render_state.as_ref() else {
                return CursorShape::Pointer;
            };
            let dom = &state.dom;
            if let Some(owner_node_id) = control {
                let id = owner_node_id.0 as usize;
                // Runtime form values outlive a scene. Interaction attributes
                // come from the current DOM so SunJS enable/type changes cannot
                // leave a stale disabled or text cursor behind.
                if dom.get_attribute(id, "disabled").is_some() {
                    return CursorShape::Pointer;
                }
                let text = dom
                    .tag_name(id)
                    .is_some_and(|tag| tag.eq_ignore_ascii_case("textarea"))
                    || (dom
                        .tag_name(id)
                        .is_some_and(|tag| tag.eq_ignore_ascii_case("input"))
                        && !matches!(
                            dom.get_attribute(id, "type")
                                .unwrap_or("text")
                                .to_ascii_lowercase()
                                .as_str(),
                            "submit"
                                | "reset"
                                | "button"
                                | "checkbox"
                                | "radio"
                                | "file"
                                | "image"
                                | "hidden"
                        ));
                return if text {
                    CursorShape::Text
                } else {
                    CursorShape::Hand
                };
            }
            if link {
                return CursorShape::Hand;
            }
            // Textarea/contenteditable have no dedicated Canvas interaction yet.
            // Inspect only the topmost object's ancestry, never objects beneath it.
            let mut node = Some(owner.0 as usize);
            while let Some(id) = node {
                if dom.get_attribute(id, "disabled").is_some() {
                    return CursorShape::Pointer;
                }
                if dom
                    .tag_name(id)
                    .is_some_and(|tag| tag.eq_ignore_ascii_case("textarea"))
                {
                    return CursorShape::Text;
                }
                if let Some(editable) = dom.get_attribute(id, "contenteditable") {
                    return if editable.is_empty()
                        || editable.eq_ignore_ascii_case("true")
                        || editable.eq_ignore_ascii_case("plaintext-only")
                    {
                        CursorShape::Text
                    } else {
                        CursorShape::Pointer
                    };
                }
                node = dom.parent(id);
            }
        }
        CursorShape::Pointer
    }

    pub(super) fn refresh_cursor(&mut self) {
        self.cursor = self
            .pointer
            .map(|point| self.cursor_at(point))
            .unwrap_or(CursorShape::Pointer);
        let region = self.source_panel_rect();
        let track = self.document_scroll.track_rect(region);
        self.document_scroll.hovered = self.document_view == DocumentView::Render
            && self.pointer.is_some_and(|point| track.contains(point));
    }

    pub(super) fn refresh_tab_title(&mut self) {
        if self.pdf.is_some() {
            return;
        }
        if self.pending_fetch {
            return;
        }
        #[cfg(feature = "dom")]
        if let Some(state) = self.render_state.as_ref() {
            let revision = (state.document_id, state.dom_revision);
            if self.title_revision == Some(revision) {
                return;
            }
            let title = state
                .dom
                .find_first_element("title")
                .and_then(|id| state.dom.element_text_content(id))
                .unwrap_or_default();
            self.tab_title = compact_title(if title.trim().is_empty() {
                &state.final_url
            } else {
                &title
            });
            self.title_revision = Some(revision);
            return;
        }
        self.tab_title = if self.navigation_url.is_empty() {
            "New page".into()
        } else {
            compact_title(&self.navigation_url)
        };
        self.title_revision = None;
    }

    pub(super) fn reload(&mut self) {
        if self.pending_fetch || self.navigation_draining {
            return;
        }
        #[cfg(feature = "dom")]
        if let Some(state) = self.render_state.as_ref() {
            self.url_input.set_text(&state.final_url);
        } else if !self.navigation_url.is_empty() {
            self.url_input.set_text(&self.navigation_url);
        }
        self.open_address(true);
    }

    pub(super) fn stop_navigation(&mut self) {
        self.shield_stats
            .cancelled
            .store(true, core::sync::atomic::Ordering::Release);
        if !self.pending_fetch {
            return;
        }
        self.pending_fetch = false;
        self.pending_post = None;
        // Keep the receiver until the single blocking worker finishes. Repeated
        // Stop/Reload cannot accumulate queued network closures or DOM buffers.
        self.navigation_draining = self.completion.is_some();
        self.document_lifecycle.begin_navigation();
        self.document_scroll.end_drag();
        if self.navigation_draining {
            if let Some(request_id) = self.active_navigation_request_id {
                self.developer_tools.network.fail_request(
                    request_id,
                    None,
                    None,
                    None,
                    "Navigation stopped",
                );
            }
        }
        self.status = "Stopped".into();
        self.render_status = "Navigation stopped".into();
        self.developer_tools.console.push(
            ConsoleSeverity::Quiet,
            ConsoleSource::Browser,
            "Navigation stopped; any pending worker result will be discarded.",
        );
    }

    pub(super) fn poll_stopped_navigation(&mut self) -> bool {
        if let Some(receiver) = self.completion.as_mut() {
            if matches!(
                receiver.try_recv(),
                Err(oneshot::error::TryRecvError::Empty)
            ) {
                return false;
            }
        }
        self.completion = None;
        self.navigation_draining = false;
        true
    }

    pub(super) fn draw_chrome_hint(&self, canvas: &mut Canvas, theme: &Theme) {
        let Some(point) = self.pointer else {
            return;
        };
        let label = if self.layout.shield.contains(point) {
            "Content Shield (Ctrl+Shift+S)"
        } else if self.devtools_button_rect().contains(point) {
            "Developer tools (F12)"
        } else if self.view_button_rect().contains(point) {
            "Page source / Render"
        } else if self.layout.back.contains(point) {
            if self.history.back.is_empty() {
                "Back: no history available"
            } else {
                "Back"
            }
        } else if self.layout.forward.contains(point) {
            if self.history.forward.is_empty() {
                "Forward: no history available"
            } else {
                "Forward"
            }
        } else if self.layout.reload.contains(point) || self.url_action_rect().contains(point) {
            if self.pending_fetch {
                "Stop loading"
            } else if self.navigation_draining {
                "Waiting for stopped request"
            } else {
                "Reload (Ctrl+R)"
            }
        } else {
            return;
        };
        let width = (F_SMALL.measure_w(label) + 16).min(self.client_bounds.w);
        let rect = Rect::new(
            (point.x - width as i32 / 2)
                .clamp(0, self.client_bounds.w.saturating_sub(width) as i32),
            self.top_bar_rect().bottom() + 3,
            width,
            24,
        );
        canvas.fill_rounded_rect(rect, 4, theme.panel_alt);
        canvas.stroke_rounded_rect(rect, 4, 1, theme.chrome.subtle_border);
        let label = fit_text(label, width.saturating_sub(16), &F_SMALL);
        Label::new(
            Rect::new(rect.x + 8, rect.y, width.saturating_sub(16), rect.h),
            &label,
        )
        .with_font(&F_SMALL)
        .draw(canvas, theme);
    }

    pub(super) fn draw_top_bar(&mut self, canvas: &mut Canvas, theme: &Theme) {
        let top = self.top_bar_rect();
        canvas.fill_rect(top, theme.panel);
        canvas.hbar(
            top.x,
            top.bottom() - 1,
            top.w,
            1,
            theme.chrome.subtle_border,
        );
        use sunlight_icons::Symbol;
        self.draw_url_bar(canvas, theme);
        for (rect, label, active) in [
            (
                self.layout.shield,
                Symbol::Security,
                self.shield.settings.enabled && self.shield_site_active(),
            ),
            (
                self.view_button_rect(),
                Symbol::Code,
                self.document_view == DocumentView::Source,
            ),
            (
                self.devtools_button_rect(),
                Symbol::Terminal,
                self.developer_tools.panel.open,
            ),
        ] {
            let hovered = self.pointer.is_some_and(|point| rect.contains(point));
            if hovered || active {
                canvas.fill_rounded_rect(rect, 5, theme.chrome.control_hover);
            }
            let color = if active {
                theme.accent
            } else {
                theme.icon_muted
            };
            chrome::icon(canvas, rect, label, 16, color);
        }
        let menu = self.menu_button_rect();
        if self.menu_open || self.pointer.is_some_and(|point| menu.contains(point)) {
            canvas.fill_rounded_rect(menu, 5, theme.chrome.control_hover);
        }
        chrome::icon(canvas, menu, Symbol::Menu, 18, theme.icon_foreground);
    }
}

fn compact_title(text: &str) -> String {
    let mut title = String::new();
    let mut count = 0;
    for word in text.split_whitespace() {
        if !title.is_empty() {
            title.push(' ');
            count += 1;
        }
        for ch in word.chars().filter(|c| !c.is_control()) {
            if count == 96 {
                return title;
            }
            title.push(ch);
            count += 1;
        }
        if count == 96 {
            return title;
        }
    }
    title
}

pub(super) fn fit_text(text: &str, width: u32, font: &dyn VecText) -> String {
    if font.measure_w(text) <= width {
        return text.into();
    }
    let mut result = String::new();
    for ch in text.chars() {
        result.push(ch);
        if font.measure_w(&result).saturating_add(font.measure_w("…")) > width {
            result.pop();
            break;
        }
    }
    if font.measure_w("…") <= width {
        result.push('…');
    }
    result
}
