use super::comparison::{Policy, STAGES};
use super::*;
use core::fmt::{self, Write};
use sunlight_ui::{widgets::Button, Canvas, Color, Theme, VecText};

static TITLE: VecFont = VecFont(FontRole::UiTitle);

#[derive(Default)]
struct Text {
    bytes: [u8; 32],
    len: usize,
}

impl Write for Text {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        let end = self.len + text.len();
        self.bytes
            .get_mut(self.len..end)
            .ok_or(fmt::Error)?
            .copy_from_slice(text.as_bytes());
        self.len = end;
        Ok(())
    }
}

impl Text {
    fn get(&self) -> &str {
        as_str(&self.bytes[..self.len])
    }

    fn number(value: u64) -> Self {
        let mut text = Self::default();
        let mut digits = [0; 20];
        let count = write_u64_into(value, &mut digits);
        for (index, digit) in digits[..count].iter().enumerate() {
            if index != 0 && (count - index) % 3 == 0 {
                let _ = text.write_char(',');
            }
            let _ = text.write_char(*digit as char);
        }
        text
    }
}

fn label(canvas: &mut Canvas, rect: Rect, font: &VecFont, color: Color, text: &str, right: bool) {
    let width = font.measure_w(text);
    let offset = if right {
        rect.w.saturating_sub(width)
    } else {
        0
    };
    if width <= rect.w {
        font.draw_vcenter(canvas, text, rect.x + offset as i32, rect.y, rect.h, color);
    } else if rect.w > 0 {
        font.draw_vcenter(&mut canvas.sub_canvas(rect), text, 0, 0, rect.h, color);
    }
}

fn surface(canvas: &mut Canvas, rect: Rect, fill: Color, rim: Color) {
    canvas.fill_rounded_rect(rect, 8, fill);
    canvas.stroke_rounded_rect(rect, 8, 1, rim);
}

fn bar(canvas: &mut Canvas, rect: Rect, progress: u16, theme: &Theme) {
    canvas.fill_rounded_rect(rect, 5, theme.border);
    let width = rect.w * u32::from(progress.min(10000)) / 10000;
    if width > 0 {
        let fill = Rect::new(rect.x, rect.y, width, rect.h);
        canvas.fill_rounded_rect(fill, 5, theme.accent);
        canvas.stroke_rounded_rect(fill, 5, 1, theme.accent.mix(theme.text, 65));
    }
}

impl BenchApp {
    pub fn dashboard(&mut self, canvas: &mut Canvas, theme: &Theme) {
        let compact = canvas.height < 570;
        let margin = if compact { 10 } else { 18 };
        let width = canvas.width.saturating_sub(2 * margin as u32);
        let accent = if theme.bg.r() < 128 {
            theme.accent.mix(theme.text, 60)
        } else {
            theme.accent.darken(70)
        };
        let base = theme.panel.mix(theme.accent, 7);
        let card = theme.panel_alt.mix(theme.accent, 10);
        let rim = theme.border.mix(theme.text, 20);
        let warm = theme.panel_alt.mix(theme.accent, 30);
        let band = |top, height| Rect::new(margin, top, width, height);
        for row in 0..canvas.height {
            canvas.hline(
                0,
                row as i32,
                canvas.width,
                base.mix(theme.bg, (row * 125 / canvas.height) as u8),
            );
        }
        let mut top = margin;
        if !compact {
            label(
                canvas,
                band(top, 24),
                &TITLE,
                theme.text,
                "SunLight Bench — System Performance Suite",
                false,
            );
            label(
                canvas,
                band(top + 24, 20),
                &F_SMALL,
                theme.text_muted,
                "Five workloads  ·  One warmup  ·  Three measured passes",
                false,
            );
            label(
                canvas,
                band(top, 32),
                &F_SMALL,
                theme.text_muted,
                profile::detect_profile(),
                true,
            );
            top += 56;
        }
        let button_width = (width / 6).min(110);
        let gap = 10;
        let step = button_width as i32 + gap;
        let pill_width = width.saturating_sub(button_width * 3 + 30).min(264);
        let pill = Rect::new(margin + step * 2, top, pill_width, 32);
        self.buttons = [margin, margin + step, pill.right() + gap]
            .map(|left| Rect::new(left, top, button_width, 32));
        for (index, rect) in self.buttons.iter().copied().enumerate() {
            let mut button = if index == 0 {
                Button::new(rect, "Run")
            } else {
                Button::secondary(rect, if index == 1 { "Serial" } else { "Close" })
            }
            .with_font(&F_MED);
            button.state = self.button_state(index);
            button.draw(canvas, theme);
            if self.focus == index {
                canvas.stroke_rounded_rect(rect.inset(-2), 6, 1, accent);
            }
        }
        surface(canvas, pill, warm, accent);
        let policy = self.policy();
        let caption = match policy {
            Policy::Eevdf => "Policy: EEVDF  /  RR rollback",
            Policy::Rr => "Policy: RR (rollback)",
            Policy::Unknown => "Policy unavailable",
        };
        label(
            canvas,
            pill.inset(6),
            &F_MED,
            theme.text,
            if pill.w >= 207 {
                caption
            } else {
                policy.label()
            },
            false,
        );
        top += 42;
        canvas.hline(margin, top, width, rim);
        label(
            canvas,
            band(top + 3, 22),
            &F_SMALL,
            accent,
            "Overview",
            false,
        );
        top += 28;
        let completed = completed_count(&self.results);
        let score = Text::number(if self.stage == Stage::Finished {
            self.headline_score()
        } else {
            self.current_run_score()
        });
        let mut cores = Text::default();
        let _ = write!(
            cores,
            "{}{}",
            self.ncores,
            if self.ncores > 1 { " (SMP)" } else { "" }
        );
        let mut progress = Text::default();
        let _ = write!(progress, "{completed}/5 Stages");
        let mut ipc = Text::default();
        if let Some((elapsed, resolution)) = self.latency {
            let prefix = if elapsed < resolution { "< " } else { "" };
            let value = elapsed.max(resolution);
            if value < 1_000_000 {
                let _ = write!(ipc, "{prefix}{} µs", value.div_ceil(1_000));
            } else {
                let _ = write!(
                    ipc,
                    "{prefix}{}.{:02} ms",
                    value / 1_000_000,
                    (value / 10_000) % 100
                );
            }
        } else {
            let _ = ipc.write_str("—");
        }
        let height = if compact { 48 } else { 60 };
        for (index, (title, value)) in [
            ("Score", if completed == 0 { "—" } else { score.get() }),
            ("Cores", cores.get()),
            ("Scheduler", policy.label()),
            ("Progress", progress.get()),
            ("IPC Latency", ipc.get()),
        ]
        .into_iter()
        .enumerate()
        {
            let stride = (width + 8) / 5;
            let rect = Rect::new(
                margin + (index as u32 * stride) as i32,
                top,
                stride.saturating_sub(8),
                height,
            );
            surface(canvas, rect, card, rim);
            let inner = rect.inset(8);
            label(
                canvas,
                Rect::new(inner.x, inner.y, inner.w, 15),
                &F_SMALL,
                theme.text_muted,
                title,
                false,
            );
            let prominent = index == 0 && !compact;
            label(
                canvas,
                Rect::new(inner.x, inner.y + 17, inner.w, height - 28),
                if prominent { &TITLE } else { &F_MED },
                if index == 0 { accent } else { theme.text },
                value,
                false,
            );
        }
        top += height as i32 + 9;
        let card_height = if compact { 49 } else { 76 };
        let mut percent = Text::default();
        let stage_bp = self.stage_progress_bp();
        let _ = write!(
            percent,
            "{}%  /  Stage {} of 5",
            stage_bp / 100,
            (completed + 1).min(5)
        );
        let mut pass = Text::default();
        if self.warming_up {
            let _ = pass.write_str("Warmup · excluded");
        } else if self.started {
            let _ = write!(
                pass,
                "Pass {} of {}",
                self.current_run_number().min(self.run_target),
                self.run_target
            );
        }
        for current in [false, true] {
            let rect = band(top, card_height);
            surface(
                canvas,
                rect,
                if current { warm } else { card },
                if current { accent.mix(rim, 120) } else { rim },
            );
            let inner = rect.inset(10);
            let text = if current {
                self.stage_name()
            } else {
                self.status_str()
            };
            let side = if current { percent.get() } else { pass.get() };
            let heading = Rect::new(inner.x, inner.y, inner.w, 18);
            label(
                canvas,
                Rect::new(heading.x, heading.y, heading.w.saturating_sub(160), 18),
                &F_MED,
                if current { accent } else { theme.text },
                text,
                false,
            );
            label(canvas, heading, &F_SMALL, theme.text, side, true);
            if !compact {
                label(
                    canvas,
                    heading.translate(0, 20),
                    &F_SMALL,
                    theme.text_muted,
                    if current {
                        self.stage_note()
                    } else {
                        self.detail_str()
                    },
                    false,
                );
            }
            let amount = if current {
                stage_bp
            } else {
                completed as u16 * 10000 / 5
            };
            bar(
                canvas,
                Rect::new(inner.x, inner.bottom() - 9, inner.w, 10),
                amount,
                theme,
            );
            top = rect.bottom() + 8;
        }
        label(canvas, band(top, 20), &F_SMALL, accent, "Results", false);
        top += 24;
        self.table(
            canvas,
            theme,
            band(
                top,
                (canvas.height as i32 - top - 36).clamp(108, 210) as u32,
            ),
            accent,
        );
        let footer = band(canvas.height as i32 - 30, 23);
        label(
            canvas,
            footer,
            &F_SMALL,
            theme.text_muted,
            match policy {
                Policy::Rr => "RR baseline · Three measured passes required",
                Policy::Eevdf if !self.started => {
                    "Delta compares measured cycles with a saved RR run"
                }
                Policy::Eevdf if self.rr_cycles[0] == 0 => {
                    "Delta unavailable · Run the suite under RR first"
                }
                Policy::Eevdf => "Cycle change vs RR median · Negative is faster",
                _ => "Scheduler telemetry unavailable",
            },
            false,
        );
        label(
            canvas,
            footer,
            &F_SMALL,
            theme.text_muted,
            self.stage.label(),
            true,
        );
    }

    fn table(&self, canvas: &mut Canvas, theme: &Theme, rect: Rect, accent: Color) {
        let row_height = rect.h / 6;
        let narrow = rect.w < 740;
        let columns = [0, 41, 53, 71, 86, 100];
        surface(canvas, rect, theme.panel, theme.border);
        for row in 0usize..=5 {
            let area = Rect::new(
                rect.x + 1,
                rect.y + row as i32 * row_height as i32,
                rect.w.saturating_sub(2),
                row_height,
            );
            let index = STAGES[row.saturating_sub(1)];
            let active = self.running && self.current_index() == Some(index);
            if row == 0 {
                canvas.fill_rounded_rect(area, 5, theme.panel_alt.mix(theme.text, 15));
            } else if active {
                canvas.fill_rect(area, theme.panel.mix(theme.accent, 35));
            }
            if row > 0 {
                canvas.hline(area.x, area.y, area.w, theme.border);
            }
            let cell = |column: usize| {
                let left = area.w * columns[column] / 100;
                let right = area.w * columns[column + 1] / 100;
                Rect::new(
                    area.x + left as i32 + 6,
                    area.y,
                    (right - left).saturating_sub(12),
                    area.h,
                )
            };
            let entry = self.results[index];
            let cycles = Text::number(entry.map_or(0, |item| item.cycles));
            let score = Text::number(entry.map_or(0, |item| item.score));
            let delta = entry.and_then(|item| self.delta_tenths(index, item.cycles));
            let mut change = Text::default();
            if let Some(value) = delta {
                let sign = if value < 0 {
                    "-"
                } else if value > 0 {
                    "+"
                } else {
                    ""
                };
                let _ = write!(change, "{sign}{}.{}%", value.abs() / 10, value.abs() % 10);
            }
            let name = if narrow && row > 0 {
                [
                    "Pi · 200k",
                    "Prime Sieve · 100k",
                    "Segmented Sieve",
                    "Matrix · 1024²",
                    "Parallel Integer Mix",
                ][row - 1]
            } else {
                scoring::BASELINES[index].0
            };
            let fields = if row == 0 {
                ["Benchmark", "State", "Cycles", "Delta vs RR", "Score"]
            } else {
                [
                    name,
                    self.row_state(index),
                    if entry.is_some() {
                        cycles.get()
                    } else if active {
                        "Executing…"
                    } else {
                        "Pending"
                    },
                    if delta.is_some() {
                        change.get()
                    } else if entry.is_some() && self.policy() == Policy::Rr {
                        "Baseline"
                    } else {
                        "—"
                    },
                    if entry.is_some() { score.get() } else { "—" },
                ]
            };
            for (column, text) in fields.iter().enumerate() {
                let color = if row == 0 {
                    theme.text
                } else if active {
                    accent
                } else if entry.is_none() && column > 0 {
                    theme.text_muted
                } else if column == 1 || (column == 3 && delta.is_some_and(|value| value < 0)) {
                    theme.ok
                } else if column == 3 && delta.is_some_and(|value| value > 0) {
                    theme.warn
                } else {
                    theme.text
                };
                let font = if narrow || cell(column).w < F_UI.measure_w(text) {
                    &F_SMALL
                } else if row == 0 {
                    &F_MED
                } else {
                    &F_UI
                };
                label(canvas, cell(column), font, color, text, column >= 2);
            }
        }
    }
}
