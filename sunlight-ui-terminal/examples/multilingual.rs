//! Wayland gallery. Pass an output directory for deterministic CPU frames.
use sun_font::{FontRole, VecFont};
use sunlight_ui::{widgets::*, App, Canvas, Event, Rect, Theme, WindowConfig, WindowDecoration};
use sunlight_ui_terminal::{PilotFont, TerminalCore, TerminalView};

static UI: VecFont = VecFont(FontRole::UiRegular);
static TITLE: VecFont = VecFont(FontRole::UiTitle);
struct Gallery {
    input: TextInput<'static, 256>,
    view: TerminalView,
    grid: TerminalCore,
    dark: bool,
}
impl Gallery {
    fn new() -> Self {
        let mut input = TextInput::new(Rect::new(24, 126, 458, 34)).with_font(&UI);
        input.active = true;
        input.set_text("گزارش Report-۱۲۳.txt");
        let mut grid = TerminalCore::with_unicode_cells(70, 3);
        grid.feed(
            "ls Documents\r\nخورشید.txt   file-گزارش-42.txt   العربية   e\u{301}   ──┐".as_bytes(),
        );
        Self {
            input,
            view: TerminalView::new(PilotFont::new(14)),
            grid,
            dark: false,
        }
    }
}
impl App for Gallery {
    fn update(&mut self, event: Event) -> bool {
        if event == Event::Key('\t') {
            self.dark = !self.dark;
            true
        } else {
            self.input.update(event)
        }
    }
    fn view(&mut self, c: &mut Canvas, _: &Theme) {
        let t = &if self.dark {
            Theme::sunlight_dark()
        } else {
            Theme::sunlight_light()
        };
        c.fill_rect(Rect::new(0, 0, c.width, c.height), t.bg);
        Label::new(
            Rect::new(24, 12, 610, 32),
            "Sunlight   /   فارسی   /   العَرَبِيَّة",
        )
        .with_font(&TITLE)
        .draw(c, t);
        TabBar::new(
            Rect::new(24, 52, 652, 32),
            &["Documents", "پرونده‌ها", "الرسائل"],
            1,
        )
        .draw_with_font(c, t, Some(&UI));
        Checkbox::new(Rect::new(24, 88, 275, 32), "نمایش نام کامل")
            .with_font(&UI)
            .draw(c, t);
        Label::new(
            Rect::new(320, 88, 350, 32),
            "é   Ελληνικά   Русский   ۱۲۳۴۵   ١٢٣٤٥",
        )
        .with_font(&UI)
        .draw(c, t);
        self.input.draw(c, t);
        Button::new(Rect::new(496, 126, 180, 34), "جستجو")
            .with_font(&UI)
            .draw(c, t);
        let columns = [
            Column {
                header: "نام",
                width: 196,
                right_align: false,
            },
            Column {
                header: "Size",
                width: 96,
                right_align: true,
            },
        ];
        Table::new(
            Rect::new(24, 178, 308, 118),
            &columns,
            &[&["خورشید.txt", "۴۲ KB"], &["ملف-02.pdf", "12 MB"]],
        )
        .with_font(&UI)
        .draw(c, t);
        ConversationBubble::new(
            Rect::new(348, 178, 328, 58),
            "سلام، امروز چطورید؟",
            ConversationBubbleKind::Assistant,
        )
        .with_font(&UI)
        .draw(c, t);
        TextView::new(
            Rect::new(348, 244, 328, 52),
            "English · العربية · فارسی\n🙂   ☀   ★",
        )
        .with_font(&UI)
        .draw(c, t);
        let rect = Rect::new(24, 314, 652, 86);
        self.view.layout(rect);
        self.view.draw(c, t, &self.grid);
        ProgressBar::new(Rect::new(24, 412, 652, 24), 0.72)
            .with_pct()
            .draw_with_font(c, t, Some(&UI));
        StatusBar::new(
            Rect::new(0, 450, 700, 30),
            "Tab toggles theme",
            "آماده",
            "UTF-8",
        )
        .draw_with_font(c, t, Some(&UI));
    }
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut gallery = Gallery::new();
    if let Some(path) = std::env::args_os().nth(1) {
        for (dark, name) in [(false, "light"), (true, "dark")] {
            let mut pixels = vec![0; 700 * 480];
            gallery.dark = dark;
            gallery.view(
                &mut Canvas::new(&mut pixels, 700, 700, 480),
                &Theme::sunlight_light(),
            );
            let mut data = b"P6\n700 480\n255\n".to_vec();
            for pixel in pixels {
                data.extend_from_slice(&pixel.to_be_bytes()[1..]);
            }
            std::fs::write(
                std::path::Path::new(&path).join(format!("gallery-{name}.ppm")),
                data,
            )?;
        }
        return Ok(());
    }
    sunlight_ui::wayland::run(
        &mut gallery,
        WindowConfig {
            title: "Multilingual text",
            width: 700,
            height: 480,
            decoration: WindowDecoration::Normal,
        },
    )
}
