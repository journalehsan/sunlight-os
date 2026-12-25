mod document;
#[cfg(test)]
mod tests;
mod view;

use document::{bounded, parse_handlers, Form, Kind, FIELD_CAP, HEIGHT, WIDTH};
use std::path::{Path, PathBuf};
use sun_font::Typography as Font;
use sunlight_ui::{
    widgets::TextInput, App, Canvas, Event, Point, Rect, Theme, WindowConfig, WindowDecoration,
};
use view::Layout;

impl Designer {
    fn fields(&self) -> Vec<Field> {
        let mut fields = vec![Field::Path];
        if let Some(index) = self.selected {
            fields.extend([
                Field::Id,
                Field::Text,
                Field::X,
                Field::Y,
                Field::W,
                Field::H,
            ]);
            if self.form.controls[index].kind == Kind::Button {
                fields.push(Field::Click)
            }
        }
        fields
    }

    fn dispatch(&mut self, event: Event) -> Result<bool, String> {
        match event {
            Event::MouseDown { x, y, button: 0 } => self.press(Point::new(x, y))?,
            Event::MouseMove { x, y } => return Ok(self.motion(Point::new(x, y))),
            Event::Click { x, y } => {
                let changed = self.motion(Point::new(x, y));
                self.drag = None;
                return Ok(changed);
            }
            Event::PointerOwnership { owned: false, .. }
            | Event::FocusChanged { focused: false } => {
                self.drag = None;
                self.confirm = None;
                return Ok(false);
            }
            Event::KeyPress { keycode: 1, .. } => {
                if self.edit.take().is_none() && self.preview.is_some() {
                    self.action(Action::Preview)?
                }
                self.confirm = None;
                self.status = "Ready".into();
            }
            Event::Key('\n') | Event::KeyPress { keycode: 0x1c, .. } => self.commit()?,
            Event::KeyPress { keycode: 0x3f, .. } => self.action(Action::Preview)?,
            Event::KeyPress {
                keycode: 0x0f,
                shift,
                ..
            } if self.preview.is_none() => {
                let fields = self.fields();
                let next = self
                    .edit
                    .as_ref()
                    .and_then(|edit| fields.iter().position(|field| *field == edit.field))
                    .map(|index| {
                        if shift {
                            index + fields.len() - 1
                        } else {
                            index + 1
                        }
                    })
                    .unwrap_or(0);
                self.commit()?;
                self.focus(fields[next % fields.len()]);
            }
            Event::KeyPress {
                keycode: 0x10,
                ctrl: true,
                ..
            } => self.action(Action::Quit)?,
            Event::KeyPress {
                keycode,
                ctrl: true,
                ..
            } if self.preview.is_none() && matches!(keycode, 0x1f | 0x18 | 0x31) => {
                self.action(match keycode {
                    0x1f => Action::Save,
                    0x18 => Action::Open,
                    _ => Action::New,
                })?
            }
            Event::KeyPress { .. } | Event::Key(_) => {
                self.confirm = None;
                return Ok(self
                    .edit
                    .as_mut()
                    .is_some_and(|edit| edit.input.update(event)));
            }
            _ => return Ok(false),
        }
        Ok(true)
    }
}

impl App for Designer {
    fn update(&mut self, event: Event) -> bool {
        self.dispatch(event).unwrap_or_else(|error| {
            self.status = error;
            true
        })
    }
    fn close_requested(&mut self) -> bool {
        if let Err(error) = self.action(Action::Quit) {
            self.status = error
        }
        true
    }
    fn view(&mut self, canvas: &mut Canvas, theme: &Theme) {
        self.layout = Layout::new(canvas.width, canvas.height);
        self.paint(canvas, theme)
    }
}

fn main() -> Result<(), String> {
    let path = std::env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            let sample = sample_path();
            std::env::current_dir()
                .ok()
                .and_then(|dir| sample.strip_prefix(dir).ok().map(PathBuf::from))
                .unwrap_or(sample)
        });
    let mut designer = Designer::open(path)?;
    sunlight_ui::wayland::run(
        &mut designer,
        WindowConfig {
            width: 1080,
            height: 620,
            title: "Solar BASIC Form Designer",
            decoration: WindowDecoration::Normal,
        },
    )
    .map_err(|error| error.to_string())
}

fn sample_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/click-form/form.xml")
}

#[derive(Clone, Copy, PartialEq)]
enum Action {
    New,
    Open,
    Save,
    Preview,
    Grid,
    Add(Kind),
    Quit,
}

#[derive(Clone, Copy, PartialEq)]
enum Field {
    Path,
    Id,
    Text,
    X,
    Y,
    W,
    H,
    Click,
    PreviewText(usize),
}

type Input = TextInput<'static, FIELD_CAP>;
struct Edit {
    field: Field,
    input: Input,
    original: String,
}

struct Drag {
    start: Point,
    bounds: Rect,
    resize: bool,
}

struct Designer {
    form: Form,
    path: PathBuf,
    selected: Option<usize>,
    layout: Layout,
    edit: Option<Edit>,
    drag: Option<Drag>,
    preview: Option<Form>,
    dirty: bool,
    confirm: Option<Action>,
    snap: bool,
    status: String,
}

impl Designer {
    fn open(path: PathBuf) -> Result<Self, String> {
        let form = Form::open(&path)?;
        let selected = (!form.controls.is_empty()).then_some(0);
        Ok(Self {
            form,
            path,
            selected,
            layout: Layout::new(1080, 620),
            edit: None,
            drag: None,
            preview: None,
            dirty: false,
            confirm: None,
            snap: true,
            status: "Form loaded".into(),
        })
    }

    fn value(&self, field: Field) -> String {
        if field == Field::Path {
            return self.path.display().to_string();
        }
        if let Field::PreviewText(index) = field {
            return self.preview.as_ref().unwrap().controls[index].text.clone();
        }
        let control = &self.form.controls[self.selected.unwrap()];
        let bounds = control.bounds;
        match field {
            Field::Id => control.id.clone(),
            Field::Text => control.text.clone(),
            Field::X => bounds.x.to_string(),
            Field::Y => bounds.y.to_string(),
            Field::W => bounds.w.to_string(),
            Field::H => bounds.h.to_string(),
            Field::Click => control.click.clone().unwrap_or_default(),
            _ => unreachable!(),
        }
    }

    fn focus(&mut self, field: Field) {
        let original = self.value(field);
        let mut input = Input::new(self.layout.field(field)).with_font(&Font::UI_REGULAR);
        input.set_text(&original);
        input.active = true;
        input.update(Event::key_press(0x1e, true, false, true, false, false));
        self.edit = Some(Edit {
            field,
            input,
            original,
        });
    }

    fn commit(&mut self) -> Result<(), String> {
        let Some(edit) = &self.edit else {
            return Ok(());
        };
        let value = edit.input.value();
        if value != edit.original {
            match edit.field {
                Field::Path => self.path = PathBuf::from(value),
                Field::PreviewText(index) => {
                    self.preview.as_mut().unwrap().controls[index].text = value.into()
                }
                field => {
                    let index = self.selected.unwrap();
                    match field {
                        Field::Id => self.form.rename(index, value)?,
                        Field::Text => self.form.set_text(index, value),
                        Field::Click => self.form.set_click(index, value)?,
                        _ => {
                            let mut bounds = self.form.controls[index].bounds;
                            let error =
                                "Use whole numbers inside the 448 x 320 form (minimum size 16).";
                            match field {
                                Field::X => bounds.x = value.parse().map_err(|_| error)?,
                                Field::Y => bounds.y = value.parse().map_err(|_| error)?,
                                Field::W => bounds.w = value.parse().map_err(|_| error)?,
                                Field::H => bounds.h = value.parse().map_err(|_| error)?,
                                _ => unreachable!(),
                            }
                            if !bounded(bounds) {
                                return Err(error.into());
                            }
                            self.form.set_bounds(index, bounds);
                        }
                    }
                    self.dirty = true;
                    self.status = "Property updated".into();
                }
            }
        }
        self.edit = None;
        Ok(())
    }

    fn action(&mut self, action: Action) -> Result<(), String> {
        self.drag = None;
        if action == Action::Quit
            && self
                .edit
                .as_ref()
                .is_some_and(|edit| edit.original != edit.input.value())
        {
            if self.confirm != Some(action) {
                self.confirm = Some(action);
                self.status = "Quit again to discard edits, or Esc to cancel".into();
                return Ok(());
            }
            self.edit = None;
        }
        self.commit()?;
        let confirmed = self.confirm.take() == Some(action);
        if self.dirty && matches!(action, Action::Quit | Action::New | Action::Open) && !confirmed {
            self.confirm = Some(action);
            self.status = "Repeat the action to discard unsaved changes, or Esc to cancel".into();
            return Ok(());
        }
        match action {
            Action::Quit => sunlight_ui::request_close(),
            Action::Preview => {
                if self.preview.take().is_none() {
                    self.preview = Some(self.form.clone());
                    self.status = "Preview running  /  Esc to return".into();
                } else {
                    self.status = "Design mode".into()
                }
            }
            _ if self.preview.is_some() => return Ok(()),
            Action::New => {
                self.form = Form::default();
                self.selected = None;
                self.dirty = false;
                self.path = "new-form/form.xml".into();
                self.status = "Choose a control to add".into();
            }
            Action::Open => {
                let mut next = Self::open(self.path.clone())?;
                next.layout = self.layout;
                *self = next;
            }
            Action::Save => {
                if self
                    .path
                    .canonicalize()
                    .ok()
                    .is_some_and(|path| Some(path) == sample_path().canonicalize().ok())
                {
                    self.path = "my-form/form.xml".into();
                    self.focus(Field::Path);
                    self.status = "Save a copy: edit the path, then press Save".into();
                    return Ok(());
                }
                if !confirmed
                    && ["form.xml", "bindings.txt", "handlers.bas"]
                        .iter()
                        .any(|name| self.path.with_file_name(name).exists())
                {
                    self.confirm = Some(action);
                    self.status =
                        "Save again to replace existing project files, or Esc to cancel".into();
                    return Ok(());
                }
                self.form.save(&self.path)?;
                self.dirty = false;
                self.status = "Saved form.xml, bindings.txt and handlers.bas".into();
            }
            Action::Grid => self.snap = !self.snap,
            Action::Add(kind) => {
                self.selected = Some(self.form.add(kind)?);
                self.dirty = true;
                self.status = format!("Added {}", kind.tag());
            }
        }
        Ok(())
    }

    fn press(&mut self, point: Point) -> Result<(), String> {
        for (rect, _, action) in self.layout.actions(self.preview.is_some(), self.snap) {
            if rect.contains(point) {
                return self.action(action);
            }
        }
        self.confirm = None;
        self.commit()?;
        if self.preview.is_none() {
            for field in self.fields() {
                if self.layout.field(field).contains(point) {
                    self.focus(field);
                    return Ok(());
                }
            }
        }
        let origin = self.layout.form.origin();
        let local = point.offset(-origin.x, -origin.y);
        let form = self.preview.as_mut().unwrap_or(&mut self.form);
        let hit = form
            .controls
            .iter()
            .rposition(|control| control.bounds.contains(local));
        if let Some(preview) = &mut self.preview {
            if let Some(index) = hit {
                let control = &preview.controls[index];
                if let Some(name) = &control.click {
                    let handlers = parse_handlers(&preview.basic)?;
                    handlers
                        .get(name)
                        .ok_or("Missing handler")?
                        .run(preview)
                        .map_err(|error| error.message)?;
                } else if control.kind == Kind::TextBox {
                    self.focus(Field::PreviewText(index))
                }
            }
            return Ok(());
        }
        let resize = self
            .selected
            .filter(|index| view::handle(self.form.controls[*index].bounds).contains(local));
        self.selected = resize.or(hit);
        self.drag = self.selected.map(|index| Drag {
            start: point,
            bounds: self.form.controls[index].bounds,
            resize: resize.is_some(),
        });
        Ok(())
    }

    fn motion(&mut self, point: Point) -> bool {
        let (Some(drag), Some(index)) = (&self.drag, self.selected) else {
            return false;
        };
        let mut bounds = drag.bounds;
        let adjust = |value: i32, delta: i32, max: i32, min: i32| {
            let next = value + delta;
            if self.snap && delta != 0 {
                ((next + 4).div_euclid(8) * 8).clamp(min, max)
            } else {
                next.clamp(min, max)
            }
        };
        let dx = point.x - drag.start.x;
        let dy = point.y - drag.start.y;
        if drag.resize {
            bounds.w = adjust(bounds.w as i32, dx, WIDTH as i32 - bounds.x, 16) as u32;
            bounds.h = adjust(bounds.h as i32, dy, HEIGHT as i32 - bounds.y, 16) as u32;
        } else {
            bounds.x = adjust(bounds.x, dx, (WIDTH - bounds.w) as i32, 0);
            bounds.y = adjust(bounds.y, dy, (HEIGHT - bounds.h) as i32, 0);
        }
        if self.form.controls[index].bounds == bounds {
            return false;
        }
        self.form.set_bounds(index, bounds);
        self.dirty = true;
        self.status = if drag.resize { "Resized" } else { "Moved" }.into();
        true
    }
}
