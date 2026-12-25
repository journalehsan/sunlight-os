#[cfg(target_os = "sunlightos")]
extern crate sunlight_libc;

use solar_basic::{Diagnostic, Handler, Handlers, LabelHost};
use sunlight_ui::widgets::{Button, Label};
use sunlight_ui::{
    App, Canvas, Column, Event, LayoutBox, Rect, Theme, WindowConfig, WindowDecoration, WindowEvent,
};

const FORM: &str = include_str!("form.xml");
const BINDINGS: &str = include_str!("bindings.txt");
const BASIC: &str = include_str!("handlers.bas");
const WIDTH: u32 = 256;
const HEIGHT: u32 = 112;

struct Control {
    id: String,
    text: String,
}

struct Form {
    button: Control,
    label: Control,
}

impl Form {
    fn load(source: &str) -> Result<Self, String> {
        let document = roxmltree::Document::parse(source).map_err(|error| error.to_string())?;
        let window = document.root_element();
        if window.tag_name().name() != "window" || window.attributes().len() != 0 {
            return Err("Expected a <window> root with no attributes.".into());
        }
        let mut children = window.children().filter(roxmltree::Node::is_element);
        let mut control = |tag| {
            let node = children
                .next()
                .filter(|node| node.tag_name().name() == tag)
                .ok_or_else(|| format!("Expected <{tag}> in <window>."))?;
            let id = node.attribute("id").filter(|id| !id.is_empty());
            let text = node.attribute("text");
            match (id, text) {
                (Some(id), Some(text))
                    if node.attributes().len() == 2
                        && !node.children().any(|child| child.is_element()) =>
                {
                    Ok(Control {
                        id: id.into(),
                        text: text.into(),
                    })
                }
                _ => Err(format!("<{tag}> needs only 'id' and 'text' attributes.")),
            }
        };
        let button = control("button")?;
        let label = control("label")?;
        if children.next().is_some() {
            return Err("Expected only a button and label in <window>.".into());
        }
        if button.id == label.id {
            return Err(format!("Duplicate widget ID '{}'.", button.id));
        }
        Ok(Self { button, label })
    }
}

impl LabelHost for Form {
    fn set_label_text(&mut self, widget_id: &str, text: &str) -> Result<(), String> {
        if widget_id != self.label.id {
            return Err(format!(
                "SETLABEL target '{widget_id}' is not a label in form.xml; available label: '{}'.",
                self.label.id
            ));
        }
        self.label.text = text.into();
        Ok(())
    }
}

struct Demo<'a> {
    form: Form,
    click: Option<&'a Handler>,
    button_bounds: Rect,
}

impl<'a> Demo<'a> {
    fn bind(form: Form, bindings: &str, handlers: &'a Handlers) -> Result<Self, String> {
        let fields: Vec<_> = bindings.split_ascii_whitespace().collect();
        let click = match fields.as_slice() {
            [] => None,
            [widget, "Click", handler] => {
                if *widget != form.button.id {
                    return Err(format!(
                        "Click source '{widget}' is not a button in form.xml; available button: '{}'.",
                        form.button.id
                    ));
                }
                Some(handlers.get(handler).ok_or_else(|| {
                    format!("Click on '{widget}' references missing handler '{handler}' in handlers.bas.")
                })?)
            }
            _ => return Err("Expected one 'widget_id Click handler_name' binding.".into()),
        };
        Ok(Self {
            form,
            click,
            button_bounds: Rect::new(0, 0, 0, 0),
        })
    }

    fn button(&self) -> Button<'_> {
        Button::new(self.button_bounds, &self.form.button.text)
    }

    fn dispatch(&mut self, event: Event) -> Result<bool, Diagnostic> {
        let activate = match event {
            Event::Click { x, y } => self.button().hit_test(x, y),
            Event::Key('\n' | '\r' | ' ') => true,
            _ => false,
        };
        if let Some(handler) = self.click.filter(|_| activate) {
            handler.run(&mut self.form)?;
            return Ok(true);
        }
        Ok(false)
    }
}

impl App for Demo<'_> {
    fn view(&mut self, canvas: &mut Canvas, theme: &Theme) {
        let bounds = Rect::new(0, 0, canvas.width, canvas.height);
        let width = bounds.w.saturating_sub(24).min(112);
        let mut children = [
            LayoutBox::new(Rect::new(0, 0, width, 32)),
            LayoutBox::new(Rect::new(0, 0, width, 24)),
        ];
        let column = Column::new(bounds).with_padding(12).with_gap(8);
        canvas.fill_rect(bounds, theme.bg);
        if column.arrange(&mut children).is_ok() {
            self.button_bounds = children[0].bounds();
            self.button().draw(canvas, theme);
            Label::new(children[1].bounds(), &self.form.label.text).draw(canvas, theme);
        } else {
            self.button_bounds = Rect::new(0, 0, 0, 0);
        }
    }

    fn update(&mut self, event: Event) -> bool {
        match self.dispatch(event) {
            Ok(redraw) => redraw,
            Err(error) => {
                eprintln!("{}", basic_error(BASIC, &error));
                false
            }
        }
    }

    fn window_event(&mut self, event: WindowEvent) -> bool {
        matches!(event, WindowEvent::Resized { .. })
    }
}

fn basic_error(source: &str, error: &Diagnostic) -> String {
    let (line, column) = error.span.line_column(source).expect("handler source span");
    format!(
        "handlers.bas:{line}:{column}: {}: {}",
        error.kind, error.message
    )
}

fn main() -> Result<(), String> {
    let form = Form::load(FORM).map_err(|error| format!("form.xml: {error}"))?;
    let handlers =
        solar_basic::parse_handlers(BASIC).map_err(|error| basic_error(BASIC, &error))?;
    let mut demo =
        Demo::bind(form, BINDINGS, &handlers).map_err(|error| format!("bindings.txt: {error}"))?;
    run(
        &mut demo,
        WindowConfig {
            width: WIDTH,
            height: HEIGHT,
            title: "Solar BASIC",
            decoration: WindowDecoration::Normal,
        },
    )
}

#[cfg(target_os = "linux")]
fn run(demo: &mut Demo<'_>, config: WindowConfig) -> Result<(), String> {
    sunlight_ui::wayland::run(demo, config).map_err(|error| error.to_string())
}

#[cfg(target_os = "sunlightos")]
fn run(demo: &mut Demo<'_>, config: WindowConfig) -> Result<(), String> {
    let mut window = sunlight_ui::Window::connect(config)
        .ok_or("Could not open a window through Sunlight Display.")?;
    window.run(demo);
    Ok(())
}

#[cfg(not(any(target_os = "linux", target_os = "sunlightos")))]
fn run(_: &mut Demo<'_>, _: WindowConfig) -> Result<(), String> {
    Err("click-form requires Sunlight Display or Linux/Wayland.".into())
}

#[cfg(test)]
mod tests;
