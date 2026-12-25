use solar_basic::{Handlers, LabelHost};
use std::{fmt::Write as _, fs, io::Write as _, path::Path};
use sunlight_ui::Rect;

pub const WIDTH: u32 = 448;
pub const HEIGHT: u32 = 320;
pub const MAX_CONTROLS: usize = 48;
pub const FIELD_CAP: usize = 1024;
const MAX_FILE: u64 = 1024 * 1024;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Button,
    Label,
    TextBox,
}

impl Kind {
    pub fn tag(self) -> &'static str {
        match self {
            Self::Button => "button",
            Self::Label => "label",
            Self::TextBox => "textbox",
        }
    }
}

#[derive(Clone)]
pub struct Control {
    pub kind: Kind,
    pub id: String,
    pub text: String,
    pub bounds: Rect,
    pub click: Option<String>,
}

#[derive(Clone, Default)]
pub struct Form {
    pub controls: Vec<Control>,
    pub basic: String,
    original_xml: Option<String>,
    original_bindings: Option<String>,
}

impl Form {
    pub fn open(path: &Path) -> Result<Self, String> {
        let read = |file: &Path, optional: bool| -> Result<String, String> {
            use std::io::Read as _;
            let file_handle = match fs::File::open(file) {
                Ok(handle) => handle,
                Err(error) if optional && error.kind() == std::io::ErrorKind::NotFound => {
                    return Ok(String::new())
                }
                Err(error) => return Err(format!("{}: {error}", file.display())),
            };
            let mut source = String::new();
            file_handle
                .take(MAX_FILE + 1)
                .read_to_string(&mut source)
                .map_err(|error| format!("{}: {error}", file.display()))?;
            if source.len() as u64 > MAX_FILE {
                return Err(format!("{} is larger than 1 MiB.", file.display()));
            }
            Ok(source)
        };
        Self::parse(
            read(path, false)?,
            read(&path.with_file_name("bindings.txt"), true)?,
            read(&path.with_file_name("handlers.bas"), true)?,
        )
    }

    pub fn parse(xml: String, bindings: String, basic: String) -> Result<Self, String> {
        let document =
            roxmltree::Document::parse(&xml).map_err(|error| format!("form.xml: {error}"))?;
        let root = document.root_element();
        if !root.has_tag_name("window") || root.attributes().len() != 0 {
            return Err("Expected <window> without attributes.".into());
        }
        let mut controls = Vec::new();
        let mut pending = None;
        for node in root.children() {
            if let Some(pi) = node.pi().filter(|pi| pi.target == "solar-layout") {
                if pending.is_some() {
                    return Err("Each solar-layout instruction must precede one control.".into());
                }
                pending = Some(parse_bounds(pi.value.unwrap_or_default())?);
            } else if node.is_element() {
                let kind = match node.tag_name().name() {
                    "button" if node.has_tag_name("button") => Kind::Button,
                    "label" if node.has_tag_name("label") => Kind::Label,
                    "textbox" if node.has_tag_name("textbox") => Kind::TextBox,
                    tag => return Err(format!("Unsupported control <{tag}>.")),
                };
                if node.attributes().len() != 2 || node.children().any(|child| child.is_element()) {
                    return Err("Controls require only id and text attributes.".into());
                }
                let id = node
                    .attribute("id")
                    .filter(|id| identifier(id))
                    .ok_or("Expected a BASIC identifier for each control.")?;
                let text = node
                    .attribute("text")
                    .filter(|text| text.len() <= FIELD_CAP)
                    .ok_or("Expected control text of at most 1024 bytes.")?;
                if controls.len() == MAX_CONTROLS {
                    return Err("This form exceeds the 48 control limit.".into());
                }
                if find(&controls, id).is_some() {
                    return Err(format!("Duplicate widget ID '{id}'."));
                }
                let bounds = pending
                    .take()
                    .unwrap_or_else(|| initial_bounds(controls.len(), kind));
                controls.push(Control {
                    kind,
                    id: id.into(),
                    text: text.into(),
                    bounds,
                    click: None,
                });
            }
        }
        if pending.is_some() {
            return Err("A solar-layout instruction has no following control.".into());
        }
        let handlers = parse_handlers(&basic)?;
        for line in bindings.lines().filter(|line| !line.trim().is_empty()) {
            let fields: Vec<_> = line.split_ascii_whitespace().collect();
            let [id, "Click", handler] = fields.as_slice() else {
                return Err("Expected 'widget_id Click handler_name' in bindings.txt.".into());
            };
            let Some(control) = controls
                .iter_mut()
                .find(|control| control.id == *id && control.kind == Kind::Button)
            else {
                return Err(format!("Click source '{id}' is not a button."));
            };
            if handlers.get(handler).is_none() || control.click.is_some() {
                return Err(format!(
                    "Missing handler or duplicate Click binding for '{id}'."
                ));
            }
            control.click = Some((*handler).into());
        }
        Ok(Self {
            controls,
            basic,
            original_xml: Some(xml),
            original_bindings: Some(bindings),
        })
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        if path.file_name().and_then(|name| name.to_str()) != Some("form.xml") {
            return Err("Choose a path ending in form.xml.".into());
        }
        let parent = path
            .parent()
            .filter(|dir| !dir.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        if parent.canonicalize().ok().is_some_and(|dir| {
            Some(dir)
                == crate::sample_path()
                    .parent()
                    .and_then(|dir| dir.canonicalize().ok())
        }) {
            return Err("Choose another folder to keep the bundled example intact.".into());
        }
        fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        let [xml, bindings, basic] = self.sources();
        let mut staged = Vec::new();
        for (name, source) in [
            ("handlers.bas", basic),
            ("bindings.txt", bindings),
            ("form.xml", xml),
        ] {
            let target = parent.join(name);
            match fs::symlink_metadata(&target) {
                Ok(metadata) if !metadata.is_file() => {
                    return Err(format!("{} is not a regular file.", target.display()))
                }
                Ok(_) => {}
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => return Err(format!("{}: {error}", target.display())),
            }
            let mut file =
                tempfile::NamedTempFile::new_in(parent).map_err(|error| error.to_string())?;
            file.write_all(source.as_bytes())
                .and_then(|()| file.as_file().sync_all())
                .map_err(|error| format!("{}: {error}", target.display()))?;
            staged.push((file, target));
        }
        for (file, target) in staged {
            file.persist(&target).map_err(|error| {
                format!("Save interrupted at {}: {}", target.display(), error.error)
            })?;
        }
        Ok(())
    }

    pub fn sources(&self) -> [String; 3] {
        let xml = self.original_xml.clone().unwrap_or_else(|| {
            let mut xml = String::from("<window>\n");
            for (index, control) in self.controls.iter().enumerate() {
                let Rect { x, y, w, h } = control.bounds;
                if control.bounds != initial_bounds(index, control.kind) {
                    writeln!(xml, "  <?solar-layout {x} {y} {w} {h}?>").unwrap();
                }
                writeln!(
                    xml,
                    "  <{} id=\"{}\" text=\"{}\" />",
                    control.kind.tag(),
                    control.id,
                    escape(&control.text)
                )
                .unwrap();
            }
            xml.push_str("</window>\n");
            xml
        });
        let bindings = self.original_bindings.clone().unwrap_or_else(|| {
            let mut bindings = String::new();
            for control in &self.controls {
                if let Some(handler) = &control.click {
                    writeln!(bindings, "{} Click {handler}", control.id).unwrap();
                }
            }
            bindings
        });
        [xml, bindings, self.basic.clone()]
    }

    pub fn add(&mut self, kind: Kind) -> Result<usize, String> {
        let needs_label = kind == Kind::Button && self.label().is_none();
        if self.controls.len() + 1 + usize::from(needs_label) > MAX_CONTROLS {
            return Err("The toolbox limit is 48 controls.".into());
        }
        let index = self.push_control(kind);
        if kind == Kind::Button {
            if needs_label {
                self.push_control(Kind::Label);
            }
            let handlers = parse_handlers(&self.basic)?;
            let handler = unique(&format!("on_{}_click", self.controls[index].id), |name| {
                handlers.get(name).is_some()
            });
            self.set_click(index, &handler)?;
        }
        Ok(index)
    }

    fn push_control(&mut self, kind: Kind) -> usize {
        let index = self.controls.len();
        self.controls.push(Control {
            kind,
            id: unique(kind.tag(), |name| find(&self.controls, name).is_some()),
            text: match kind {
                Kind::Button => "Button",
                Kind::Label => "Label",
                Kind::TextBox => "",
            }
            .into(),
            bounds: initial_bounds(index, kind),
            click: None,
        });
        self.original_xml = None;
        index
    }

    pub fn rename(&mut self, index: usize, id: &str) -> Result<(), String> {
        let control = &self.controls[index];
        if id == control.id {
            return Ok(());
        }
        if !identifier(id) || find(&self.controls, id).is_some() {
            return Err("Use a unique BASIC identifier (letters, digits, underscores).".into());
        }
        if control.kind == Kind::Label {
            self.basic = rename_label(&self.basic, &control.id, id);
        }
        if control.click.is_some() {
            self.original_bindings = None;
        }
        self.controls[index].id = id.into();
        self.original_xml = None;
        Ok(())
    }

    pub fn set_click(&mut self, index: usize, name: &str) -> Result<(), String> {
        if self.controls[index].kind != Kind::Button || (!name.is_empty() && !identifier(name)) {
            return Err("Click handlers require a button and a BASIC identifier.".into());
        }
        if self.controls[index].click.as_deref().unwrap_or_default() == name {
            return Ok(());
        }
        if !name.is_empty() && parse_handlers(&self.basic)?.get(name).is_none() {
            let label = self
                .label()
                .ok_or("Add a Label before creating a Click handler.")?;
            if !self.basic.is_empty() && !self.basic.ends_with('\n') {
                self.basic.push('\n');
            }
            writeln!(self.basic, "SUB {name}\n    SETLABEL {label}, 0\nEND SUB").unwrap();
        }
        self.controls[index].click = (!name.is_empty()).then(|| name.into());
        self.original_bindings = None;
        Ok(())
    }

    fn label(&self) -> Option<String> {
        self.controls
            .iter()
            .find(|control| control.kind == Kind::Label)
            .map(|control| control.id.clone())
    }

    pub fn set_text(&mut self, index: usize, value: &str) {
        if self.controls[index].text != value {
            self.controls[index].text = value.into();
            self.original_xml = None;
        }
    }

    pub fn set_bounds(&mut self, index: usize, bounds: Rect) {
        if self.controls[index].bounds != bounds {
            self.controls[index].bounds = bounds;
            self.original_xml = None;
        }
    }
}

impl LabelHost for Form {
    fn set_label_text(&mut self, id: &str, text: &str) -> Result<(), String> {
        let index = find(&self.controls, id)
            .filter(|index| {
                self.controls[*index].id == id && self.controls[*index].kind == Kind::Label
            })
            .ok_or_else(|| format!("SETLABEL target '{id}' is not a label."))?;
        self.controls[index].text = text.into();
        Ok(())
    }
}

pub fn parse_handlers(source: &str) -> Result<Handlers, String> {
    solar_basic::parse_handlers(source).map_err(|error| {
        let (line, column) = error.span.line_column(source).unwrap_or((1, 1));
        format!("handlers.bas:{line}:{column}: {}", error.message)
    })
}

pub fn bounded(bounds: Rect) -> bool {
    bounds.x >= 0
        && bounds.y >= 0
        && (16..=WIDTH).contains(&bounds.w)
        && (16..=HEIGHT).contains(&bounds.h)
        && u32::try_from(bounds.x).unwrap() <= WIDTH - bounds.w
        && u32::try_from(bounds.y).unwrap() <= HEIGHT - bounds.h
}

fn parse_bounds(source: &str) -> Result<Rect, String> {
    let parts: Vec<_> = source.split_ascii_whitespace().collect();
    if let [left, top, width, height] = parts.as_slice() {
        if let (Ok(left), Ok(top), Ok(width), Ok(height)) =
            (left.parse(), top.parse(), width.parse(), height.parse())
        {
            let bounds = Rect::new(left, top, width, height);
            if bounded(bounds) {
                return Ok(bounds);
            }
        }
    }
    Err("Expected solar-layout x y w h within the 448 × 320 form.".into())
}

fn initial_bounds(index: usize, kind: Kind) -> Rect {
    let width = if kind == Kind::TextBox { 128 } else { 112 };
    let height = if kind == Kind::Label { 24 } else { 32 };
    Rect::new(
        12 + ((index / 7) % 3) as i32 * 144,
        12 + (index % 7) as i32 * 40,
        width,
        height,
    )
}

fn find(controls: &[Control], id: &str) -> Option<usize> {
    controls.iter().position(|control| control.id == id)
}

fn identifier(value: &str) -> bool {
    let mut bytes = value.bytes();
    value.len() <= FIELD_CAP
        && matches!(bytes.next(), Some(b'a'..=b'z' | b'A'..=b'Z' | b'_'))
        && bytes.all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
}

fn unique(base: &str, exists: impl Fn(&str) -> bool) -> String {
    std::iter::once(base.to_owned())
        .chain((2..).map(|suffix| format!("{base}{suffix}")))
        .find(|name| !exists(name))
        .unwrap()
}

fn rename_label(source: &str, old: &str, new: &str) -> String {
    let mut result = String::with_capacity(source.len());
    for line in source.split_inclusive('\n') {
        let body = line.trim_start_matches([' ', '\t']);
        if let Some((keyword, rest)) = body.split_once([' ', '\t']) {
            let args = rest.trim_start_matches([' ', '\t']);
            if keyword.eq_ignore_ascii_case("SETLABEL")
                && args
                    .split_once(',')
                    .is_some_and(|(target, _)| target.trim_end_matches([' ', '\t']) == old)
            {
                result.push_str(&line[..line.len() - args.len()]);
                result.push_str(new);
                result.push_str(&args[old.len()..]);
                continue;
            }
        }
        result.push_str(line);
    }
    result
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('\t', "&#9;")
        .replace('\n', "&#10;")
        .replace('\r', "&#13;")
}
