use super::{TransferWindow, DETAILED};
use sun_font::{draw_text, draw_text_centered, measure_text, FontRole, TextStyle};
use sunlight_libc::file_ops::job::{self, History, State};
use sunlight_ui::{Canvas, Color, Point, Rect, Theme};

pub(super) fn paint(view: &mut TransferWindow, now: u64) {
    let (Some(window), Some(active)) = (&mut view.window, &view.active) else {
        return;
    };
    let status = active.shared.lock();
    let state = status.state;
    let counts = status.counts;
    let elapsed = status.active(now);
    let current = status.current.clone();
    let conflict = status.conflict.clone();
    let error = status.result.as_ref().and_then(|result| result.error);
    drop(status);
    let theme = if view.light {
        Theme::sunlight_light()
    } else {
        Theme::sunlight_dark()
    };
    let buttons = TransferWindow::buttons(window, conflict.is_some());
    let canvas = &mut window.canvas();
    let width = canvas.width;
    let inner = width.saturating_sub(40);
    let accent = match state {
        State::Paused | State::PauseRequested => theme.warn,
        State::Completed => theme.ok,
        State::Failed | State::CompletedWithErrors => theme.danger,
        _ => theme.accent,
    };
    canvas.fill_rect(Rect::new(0, 0, width, canvas.height), theme.bg);
    let badge = Rect::new(20, 19, 42, 42);
    canvas.fill_rounded_rect(badge, 10, theme.panel_alt);
    draw_text_centered(
        canvas,
        badge,
        if active.clipboard.cut { "→" } else { "↗" },
        &TextStyle::new(FontRole::UiTitle, accent),
    );
    let count = active.clipboard.paths.len();
    let description = if conflict.is_some() {
        "A file or folder already exists".to_owned()
    } else {
        format!(
            "{} {} selected {}",
            if active.clipboard.cut {
                "Moving"
            } else {
                "Copying"
            },
            count,
            if count == 1 { "item" } else { "items" }
        )
    };
    text(
        canvas,
        76,
        18,
        inner.saturating_sub(56),
        &description,
        FontRole::UiTitle,
        theme.text,
    );
    let label = match state {
        State::Queued => "Queued",
        State::Preparing => "Preparing transfer…",
        State::Running => "Transfer in progress",
        State::PauseRequested => "Pausing at the next safe checkpoint…",
        State::Paused => "Paused",
        State::ResumeRequested => "Resuming…",
        State::WaitingForConflict => "Choose how to handle this name",
        State::Cancelling => "Cancelling and releasing files…",
        State::Finalizing => "Finalizing the current item…",
        State::Completed => "Transfer complete",
        State::CompletedWithErrors => "Finished with some items left",
        State::Cancelled => "Cancelled · published items kept",
        State::Failed => "Transfer failed",
    };
    let status_label = if view.queue.is_empty() {
        label.to_owned()
    } else {
        format!("{label}  ·  {} queued", view.queue.len())
    };
    text(
        canvas,
        76,
        43,
        inner.saturating_sub(56),
        &status_label,
        FontRole::UiMedium,
        accent,
    );
    let focus = view.focused.then_some(view.focus);
    if let Some(conflict) = &conflict {
        detail(canvas, &theme, inner, 86, "Incoming", &conflict.source);
        detail(
            canvas,
            &theme,
            inner,
            112,
            "Size / date",
            &metadata(conflict.incoming),
        );
        detail(
            canvas,
            &theme,
            inner,
            151,
            "Existing",
            &conflict.destination,
        );
        detail(
            canvas,
            &theme,
            inner,
            177,
            "Size / date",
            &conflict
                .existing
                .map_or_else(|| "Unavailable".into(), metadata),
        );
        text(
            canvas,
            20,
            224,
            inner,
            "The existing destination will be preserved.",
            FontRole::UiRegular,
            theme.text_dim,
        );
        text(
            canvas,
            20,
            249,
            inner,
            "Keep Both uses an unused name. Skip leaves this item in place.",
            FontRole::UiRegular,
            theme.text_dim,
        );
        text(
            canvas,
            20,
            canvas.height as i32 - 84,
            inner,
            if view.apply {
                "[x] Apply to remaining conflicts (A)"
            } else {
                "[ ] Apply to remaining conflicts (A)"
            },
            FontRole::UiRegular,
            theme.text,
        );
        draw_buttons(
            canvas,
            &theme,
            buttons,
            ["Skip", "Keep Both", "Cancel"],
            [true; 3],
            focus,
        );
        path_preview(
            canvas,
            &theme,
            view.pointer,
            &[(86, &conflict.source), (151, &conflict.destination)],
        );
    } else {
        let percent = counts.percent(state);
        let value = percent.map_or_else(
            || "Calculating…".into(),
            |value| format!("{value}% complete"),
        );
        text(canvas, 20, 67, inner, &value, FontRole::UiTitle, theme.text);
        canvas.fill_rounded_rect(Rect::new(20, 98, inner, 7), 3, theme.panel_alt);
        if let Some(percent) = percent {
            if percent != 0 {
                canvas.fill_rounded_rect(Rect::new(20, 98, inner * percent / 100, 7), 3, accent);
            }
        } else if !state.terminal() {
            let segment = inner / 5;
            let travel = inner.saturating_sub(segment);
            let step = (now / 12_000_000) as u32 % travel.max(1);
            canvas.fill_rounded_rect(Rect::new(20 + step as i32, 98, segment, 7), 3, accent);
        }
        let note = error
            .or(view.note)
            .unwrap_or(if state == State::Finalizing {
                "Publication may finish before cancellation takes effect."
            } else {
                ""
            });
        text(
            canvas,
            20,
            112,
            inner,
            note,
            FontRole::UiSmall,
            theme.text_dim,
        );
        if view.details && canvas.height >= DETAILED {
            let rate = active.history.iter().last().and_then(|sample| sample.rate);
            let speed = rate
                .filter(|_| state != State::Paused)
                .map_or_else(|| "—".into(), |rate| format!("{}/s", units(rate)));
            let name = if active.clipboard.cut {
                "Metadata move".into()
            } else {
                format!("Transfer speed   {speed}")
            };
            text(canvas, 20, 141, inner, &name, FontRole::UiBold, theme.text);
            if !active.clipboard.cut {
                graph(
                    canvas,
                    Rect::new(20, 164, inner, 76),
                    &theme,
                    &active.history,
                );
            }
            let source = if count == 1 {
                active.clipboard.paths[0]
                    .rsplit_once('/')
                    .map_or(
                        "/",
                        |(folder, _)| if folder.is_empty() { "/" } else { folder },
                    )
            } else {
                "Multiple locations · see current item"
            };
            detail(canvas, &theme, inner, 251, "From", source);
            detail(canvas, &theme, inner, 271, "To", &active.destination);
            detail(canvas, &theme, inner, 291, "Current item", &current);
            let remaining = counts.remaining().map_or_else(
                || "Calculating…".into(),
                |(bytes, items)| {
                    if active.clipboard.cut {
                        format!("{items} item(s)")
                    } else {
                        format!("{items} item(s)  ·  {}", units(bytes))
                    }
                },
            );
            detail(canvas, &theme, inner, 311, "Remaining", &remaining);
            let time_left = if active.clipboard.cut || state.terminal() {
                "—".into()
            } else {
                job::eta(counts, elapsed).map_or_else(
                    || "Calculating…".into(),
                    |secs| format!("About {}", duration(secs)),
                )
            };
            detail(canvas, &theme, inner, 331, "Time left", &time_left);
            if !active.clipboard.cut {
                let total = counts
                    .total
                    .map_or_else(|| "—".into(), |(bytes, _)| units(bytes));
                let average = if counts.bytes == 0 {
                    "—".into()
                } else {
                    job::rate(counts.bytes, elapsed)
                        .map_or_else(|| "—".into(), |rate| format!("{}/s", units(rate)))
                };
                detail(
                    canvas,
                    &theme,
                    inner,
                    351,
                    "Transferred",
                    &format!("{} / {total}  ·  Avg {average}", units(counts.bytes)),
                );
            }
            path_preview(
                canvas,
                &theme,
                view.pointer,
                &[(251, source), (271, &active.destination), (291, &current)],
            );
        }
        let pause = matches!(
            state,
            State::Preparing | State::Running | State::PauseRequested | State::Paused
        );
        draw_buttons(
            canvas,
            &theme,
            buttons,
            [
                if view.details {
                    "Fewer Details"
                } else {
                    "More Details"
                },
                if matches!(state, State::Paused | State::PauseRequested) {
                    "Resume"
                } else {
                    "Pause"
                },
                if state.terminal() { "Close" } else { "Cancel" },
            ],
            [true, pause, state != State::Cancelling],
            focus,
        );
    }
    window.commit();
}

fn draw_buttons(
    canvas: &mut Canvas,
    theme: &Theme,
    buttons: [Rect; 3],
    labels: [&str; 3],
    enabled: [bool; 3],
    focus: Option<usize>,
) {
    for (index, (rect, label)) in buttons.into_iter().zip(labels).enumerate() {
        let foreground = if enabled[index] {
            theme.text
        } else {
            theme.text_muted
        };
        let border = if focus == Some(index) && enabled[index] {
            theme.accent
        } else {
            theme.border
        };
        canvas.fill_rounded_rect_with_border(rect, 6, theme.panel_alt, border, 1);
        draw_text_centered(
            canvas,
            rect,
            label,
            &TextStyle::new(FontRole::UiMedium, foreground),
        );
    }
}

fn path_preview(canvas: &mut Canvas, theme: &Theme, point: Point, rows: &[(i32, &str)]) {
    if point.x < 129 {
        return;
    }
    let Some((y, value)) = rows.iter().find(|(y, value)| {
        point.y >= *y
            && point.y < *y + 19
            && measure_text(value, FontRole::UiRegular).w > canvas.width.saturating_sub(151)
    }) else {
        return;
    };
    let width = canvas.width.saturating_sub(44);
    let mut rest = *value;
    let area = Rect::new(20, (*y - 100).max(6), width + 4, 100);
    canvas.fill_rounded_rect_with_border(area, 6, theme.panel, theme.border, 1);
    for row in 0..5 {
        if rest.is_empty() {
            break;
        }
        let limit = width.saturating_sub(18);
        let end = fitting(rest, limit, FontRole::UiRegular);
        text(
            canvas,
            28,
            area.y + 5 + row * 18,
            limit,
            if row == 4 { rest } else { &rest[..end] },
            FontRole::UiRegular,
            theme.text,
        );
        rest = &rest[end..];
    }
}

fn units(bytes: u64) -> String {
    let mut scale = 1u64;
    let names = ["Bytes", "KiB", "MiB", "GiB", "TiB"];
    let mut index = 0;
    while index < names.len() - 1 && bytes / scale >= 1024 {
        index += 1;
        scale *= 1024;
    }
    if index == 0 {
        format!("{bytes} {}", names[index])
    } else {
        let tenths = (u128::from(bytes) * 10 / u128::from(scale)) as u64;
        format!("{}.{} {}", tenths / 10, tenths % 10, names[index])
    }
}

fn duration(seconds: u64) -> String {
    if seconds < 60 {
        format!("{seconds} s")
    } else if seconds < 3600 {
        format!("{} min", seconds.div_ceil(60))
    } else {
        format!("{} h {} min", seconds / 3600, seconds / 60 % 60)
    }
}

fn metadata((bytes, modified): (u64, u64)) -> String {
    if modified == 0 {
        return units(bytes);
    }
    format!(
        "{}  ·  Modified: {} UTC (Unix time)",
        units(bytes),
        modified / 1_000_000_000
    )
}

fn fitting(value: &str, width: u32, role: FontRole) -> usize {
    if measure_text(value, role).w <= width {
        return value.len();
    }
    let mut end = 0;
    for (index, ch) in value.char_indices() {
        let next = index + ch.len_utf8();
        if measure_text(&value[..next], role).w > width {
            break;
        }
        end = next;
    }
    end
}

fn text(
    canvas: &mut Canvas,
    x: i32,
    y: i32,
    width: u32,
    value: &str,
    role: FontRole,
    color: Color,
) {
    let style = TextStyle::new(role, color);
    if measure_text(value, role).w <= width {
        draw_text(canvas, value, x, y, &style);
    } else {
        let end = fitting(value, width.saturating_sub(measure_text("…", role).w), role);
        draw_text(canvas, &format!("{}…", &value[..end]), x, y, &style);
    }
}

fn detail(canvas: &mut Canvas, theme: &Theme, width: u32, y: i32, label: &str, value: &str) {
    text(canvas, 20, y, 103, label, FontRole::UiSmall, theme.text_dim);
    text(
        canvas,
        129,
        y,
        width.saturating_sub(109),
        value,
        FontRole::UiRegular,
        theme.text,
    );
}

fn graph(canvas: &mut Canvas, rect: Rect, theme: &Theme, history: &History) {
    let background = theme.panel;
    let gold = theme.accent;
    let fill = background.mix(gold, 52);
    let grid = background.mix(theme.border, 130);
    canvas.fill_rect(rect, background);
    for col in 1..10 {
        canvas.vline(rect.x + (rect.w * col / 10) as i32, rect.y, rect.h, grid);
    }
    for row in 1..4 {
        canvas.hline(rect.x, rect.y + (rect.h * row / 4) as i32, rect.w, grid);
    }
    let Some(last) = history.iter().last() else {
        canvas.draw_rect(rect, theme.border);
        return;
    };
    let first = history.iter().next().unwrap().wall;
    let duration = last
        .wall
        .saturating_sub(first)
        .clamp(5_000_000_000, 60_000_000_000);
    let left = last.wall.saturating_sub(duration);
    let peak = history
        .iter()
        .filter(|sample| sample.wall >= left)
        .filter_map(|sample| sample.rate)
        .max()
        .unwrap_or(0);
    let scale = peak
        .max(1024)
        .checked_next_power_of_two()
        .unwrap_or(u64::MAX);
    let mut previous: Option<(i32, i32)> = None;
    for sample in history.iter().filter(|sample| sample.wall >= left) {
        let Some(rate) = sample.rate else {
            previous = None;
            continue;
        };
        let width = u128::from(rect.w.saturating_sub(3));
        let x = rect.x + 1 + (u128::from(sample.wall - left) * width / u128::from(duration)) as i32;
        let y = rect.bottom()
            - 2
            - (u128::from(rate) * u128::from(rect.h - 4) / u128::from(scale)) as i32;
        if let Some((old_x, old_y)) = previous {
            for col in old_x..=x {
                let top = old_y + (y - old_y) * (col - old_x) / (x - old_x).max(1);
                canvas.vline(col, top, (rect.bottom() - 1 - top).max(0) as u32, fill);
                canvas.vline(col, top, 2, gold);
            }
        } else {
            canvas.vline(x, y, (rect.bottom() - 1 - y).max(0) as u32, fill);
            canvas.put_pixel(x, y, gold);
        }
        previous = Some((x, y));
    }
    canvas.draw_rect(rect, theme.border);
    text(
        canvas,
        rect.x + 6,
        rect.y + 3,
        115,
        &format!("{}/s", units(scale)),
        FontRole::UiSmall,
        theme.text_muted,
    );
}
