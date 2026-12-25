use super::*;
use sunlight_ui::{
    widgets::{Button, Label},
    Color, VecText,
};

#[derive(Clone, Copy)]
pub struct Layout {
    left: i32,
    right: i32,
    width: i32,
    height: i32,
    pub form: Rect,
}

impl Layout {
    pub fn new(width: u32, height: u32) -> Self {
        let width = width.max(800) as i32;
        let height = height.max(520) as i32;
        let left = (width / 6).clamp(120, 176);
        let right = width - (width / 4).clamp(200, 282);
        let form = Rect::new(
            (left + right - WIDTH as i32) / 2,
            (height - HEIGHT as i32) / 2 + 52,
            WIDTH,
            HEIGHT,
        );
        Self {
            left,
            right,
            width,
            height,
            form,
        }
    }

    pub fn actions(self, running: bool, snap: bool) -> Vec<(Rect, &'static str, Action)> {
        let preview = Rect::new(self.width - 144, 12, 128, 34);
        if running {
            return vec![(preview, "Stop preview", Action::Preview)];
        }
        let tool = |row| Rect::new(12, 156 + row * 44, (self.left - 24) as u32, 36);
        vec![
            (Rect::new(190, 12, 68, 34), "New", Action::New),
            (Rect::new(266, 12, 68, 34), "Open", Action::Open),
            (Rect::new(342, 12, 68, 34), "Save", Action::Save),
            (
                Rect::new(self.width - 276, 12, 120, 34),
                if snap { "Snap: 8 px" } else { "Snap: off" },
                Action::Grid,
            ),
            (preview, "Preview   F5", Action::Preview),
            (tool(0), "Button", Action::Add(Kind::Button)),
            (tool(1), "Label", Action::Add(Kind::Label)),
            (tool(2), "TextBox", Action::Add(Kind::TextBox)),
        ]
    }

    pub fn field(self, field: Field) -> Rect {
        let row = match field {
            Field::Path => return Rect::new(86, 62, (self.width - 102) as u32, 30),
            Field::Id => 0,
            Field::Text => 1,
            Field::X => 2,
            Field::Y => 3,
            Field::W => 4,
            Field::H => 5,
            Field::Click => 7,
            Field::PreviewText(_) => return self.form,
        };
        Rect::new(
            self.right + 74,
            158 + row * 40,
            (self.width - self.right - 88) as u32,
            32,
        )
    }
}

pub fn handle(bounds: Rect) -> Rect {
    Rect::new(bounds.right() - 4, bounds.bottom() - 4, 11, 11)
}

fn fit(text: &str, width: u32) -> &str {
    let mut end = 0;
    for (offset, character) in text.char_indices() {
        let next = offset + character.len_utf8();
        if Font::UI_REGULAR.measure_w(&text[..next]) > width {
            break;
        }
        end = next;
    }
    &text[..end]
}

impl Designer {
    fn input(&mut self, canvas: &mut Canvas, theme: &Theme, field: Field, rect: Rect) {
        if let Some(edit) = self.edit.as_mut().filter(|edit| edit.field == field) {
            edit.input.rect = rect;
            edit.input.draw(canvas, theme);
        } else {
            let mut input = Input::new(rect).with_font(&Font::UI_REGULAR);
            input.set_text(&self.value(field));
            input.draw(canvas, theme);
        }
    }

    pub fn paint(&mut self, canvas: &mut Canvas, base: &Theme) {
        let mut palette = base.clone();
        palette.bg = Color::rgb(27, 28, 30);
        palette.panel = Color::rgb(43, 44, 47);
        palette.panel_alt = Color::rgb(54, 55, 58);
        palette.border = Color::rgb(75, 75, 78);
        palette.accent = Color::rgb(245, 147, 55);
        let theme = &palette;
        let layout = self.layout;
        let Layout {
            left,
            right,
            width,
            height,
            form,
            ..
        } = layout;
        let running = self.preview.is_some();
        let heading = |canvas: &mut Canvas, x, y, text: &str| {
            Font::UI_BOLD.draw_vcenter(canvas, text, x, y, 32, theme.text);
        };
        canvas.fill_rect(Rect::new(0, 0, width as u32, height as u32), theme.bg);
        canvas.fill_rect(Rect::new(0, 0, width as u32, 102), theme.panel);
        canvas.fill_rect(Rect::new(14, 16, 4, 26), theme.accent);
        heading(canvas, 28, 13, "Solar BASIC");
        Font::UI_SMALL.draw_vcenter(canvas, "FORM", 126, 14, 32, theme.accent);
        heading(canvas, 16, 61, if self.dirty { "File *" } else { "File" });
        self.input(canvas, theme, Field::Path, layout.field(Field::Path));
        if !running {
            for (start, end) in [(0, left), (right, width)] {
                canvas.fill_rect(
                    Rect::new(start, 103, (end - start) as u32, (height - 136) as u32),
                    theme.panel,
                );
            }
            heading(canvas, 14, 112, "Toolbox");
            heading(canvas, right + 14, 112, "Properties");
            if self.selected.is_none() {
                Font::UI_REGULAR.draw(canvas, "Select a control", right + 14, 168, theme.text_dim);
            }
            for field in self.fields().into_iter().skip(1) {
                let label = match field {
                    Field::Id => "id",
                    Field::Text => "text",
                    Field::X => "x",
                    Field::Y => "y",
                    Field::W => "w",
                    Field::H => "h",
                    Field::Click => {
                        heading(canvas, right + 14, 402, "Events");
                        "on_click"
                    }
                    _ => unreachable!(),
                };
                let rect = layout.field(field);
                Font::UI_REGULAR.draw_vcenter(
                    canvas,
                    label,
                    right + 12,
                    rect.y,
                    rect.h,
                    theme.text_muted,
                );
                self.input(canvas, theme, field, rect);
            }
        }
        for (rect, label, action) in layout.actions(running, self.snap) {
            let button = if action == Action::Preview {
                Button::new(rect, label)
            } else {
                Button::secondary(rect, label)
            };
            button.with_font(&Font::UI_MEDIUM).draw(canvas, theme);
            if matches!(action, Action::Add(_)) {
                canvas.fill_rect(Rect::new(rect.x, rect.y, 3, rect.h), theme.accent);
            }
        }
        let title = Rect::new(form.x, form.y - 32, form.w, 32);
        canvas.fill_rect(title, theme.panel_alt);
        heading(canvas, title.x + 12, title.y, "Solar BASIC");
        Font::UI_SMALL.draw_vcenter(
            canvas,
            if running { "PREVIEW" } else { "448 x 320" },
            title.right() - 86,
            title.y,
            32,
            theme.accent,
        );
        canvas.fill_rect(form, theme.panel);
        if !running {
            for top in (0..HEIGHT as i32).step_by(8) {
                for left in (0..WIDTH as i32).step_by(8) {
                    canvas.put_pixel(form.x + left, form.y + top, theme.border);
                }
            }
        }
        canvas.draw_rect(
            Rect::new(title.x, title.y, WIDTH, HEIGHT + 32).inset(-1),
            theme.border,
        );
        let model = self.preview.as_ref().unwrap_or(&self.form);
        for (index, control) in model.controls.iter().enumerate() {
            let rect = control.bounds.translate(form.x, form.y);
            let text = fit(&control.text, rect.w.saturating_sub(6));
            match control.kind {
                Kind::Button => Button::new(rect, text)
                    .with_font(&Font::UI_REGULAR)
                    .draw(canvas, theme),
                Kind::Label => {
                    if !running {
                        canvas.draw_rect(rect, theme.border)
                    }
                    Label::new(rect.inset(2), text)
                        .with_font(&Font::UI_REGULAR)
                        .draw(canvas, theme)
                }
                Kind::TextBox => {
                    if let Some(edit) = self
                        .edit
                        .as_mut()
                        .filter(|edit| edit.field == Field::PreviewText(index))
                    {
                        edit.input.rect = rect;
                        edit.input.draw(canvas, theme);
                    } else {
                        let mut input = Input::new(rect).with_font(&Font::UI_REGULAR);
                        input.set_text(&control.text);
                        input.draw(canvas, theme);
                    }
                }
            }
        }
        if let Some(index) = self.selected.filter(|_| !running) {
            let rect = model.controls[index].bounds.translate(form.x, form.y);
            canvas.draw_rect(rect.inset(-3), theme.accent);
            canvas.fill_rect(handle(rect), theme.accent);
        }
        let bar = Rect::new(0, height - 32, width as u32, 32);
        canvas.fill_rect(bar, theme.panel_alt);
        Font::UI_REGULAR.draw_vcenter(
            canvas,
            fit(&self.status, bar.w - 210),
            14,
            bar.y,
            32,
            theme.text,
        );
        let info = format!(
            "{} controls   /   {}",
            model.controls.len(),
            if running { "Preview" } else { "Design" }
        );
        Font::UI_MEDIUM.draw_vcenter(canvas, &info, width - 178, bar.y, 32, theme.accent);
    }
}
