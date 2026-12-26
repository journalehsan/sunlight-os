use crate::catalog::{self, Entry};
use alloc::{format, string::String, vec, vec::Vec};
use sun_font::{draw_text_vcenter, FontRole, TextStyle};
use sunlight_libc::{close, open, read};
use sunlight_ui::{
    paint::Canvas, theme::Theme, App, Event, Rect, Window, WindowConfig, WindowDecoration,
};

fn load(path: &[u8]) -> Result<Vec<Entry>, &'static str> {
    let fd = open(path).map_err(|_| "Cannot open certificate file")?;
    let mut bytes = vec![0; catalog::LIMIT + 1];
    let result = (|| {
        let mut used = 0;
        while used < bytes.len() {
            let count = read(fd, &mut bytes[used..]).map_err(|_| "Cannot read certificate file")?;
            if count == 0 {
                break;
            }
            used += count;
        }
        catalog::file(&bytes[..used])
    })();
    let _ = close(fd);
    result
}

#[derive(Default)]
struct Manager {
    entries: Vec<Entry>,
    rows: Vec<usize>,
    query: String,
    selected: usize,
    page: usize,
    tab: Option<usize>,
    scroll: usize,
    last: Option<(usize, u64)>,
    width: i32,
    error: Option<&'static str>,
    file: bool,
    sort: Option<usize>,
    reverse: bool,
}
const HEADERS: [&str; 5] = ["Subject", "Issuer", "Expires", "Source", "Trust"];
const TABS: [&str; 4] = ["General", "Details", "Certification Path", "Back"];
const ROW: i32 = 30;
impl Manager {
    fn filter(&mut self) {
        let query = self.query.to_lowercase();
        self.rows = (0..self.entries.len())
            .filter(|index| {
                self.entries[*index]
                    .fields
                    .iter()
                    .any(|field| field.to_lowercase().contains(&query))
            })
            .collect();
        if let Some(column) = self.sort {
            self.rows
                .sort_by_key(|index| &self.entries[*index].fields[column]);
            if self.reverse {
                self.rows.reverse()
            }
        }
        self.selected = 0;
        self.last = None;
    }
    fn move_by(&mut self, delta: isize) {
        if self.tab.is_some() {
            self.scroll = self.scroll.saturating_add_signed(delta)
        } else {
            self.selected = self
                .selected
                .saturating_add_signed(delta)
                .min(self.rows.len().saturating_sub(1))
        }
    }
    fn left(&self) -> i32 {
        if self.width >= 760 {
            160
        } else {
            0
        }
    }
    fn edge(&self, index: usize) -> i32 {
        self.left() + (self.width - self.left()) * [0, 28, 55, 73, 84, 100][index] / 100
    }
    fn first(&self) -> usize {
        self.selected / self.page.max(1) * self.page.max(1)
    }
    fn details(&self, entry: &Entry, tab: usize) -> Vec<String> {
        match tab {
            0 => HEADERS
                .iter()
                .zip(&entry.fields)
                .map(|(label, value)| format!("{label}: {value}"))
                .chain(
                    entry
                        .details
                        .iter()
                        .filter(|line| line.starts_with("Valid from"))
                        .cloned(),
                )
                .collect(),
            1 => entry.details.clone(),
            _ if entry.installed => vec![
                entry.fields[0].clone(),
                "Exact match: system HTTPS trust anchor (Mozilla 1.0.12).".into(),
                "Website identity and validity are checked at connection time.".into(),
            ],
            _ => vec![
                entry.fields[0].clone(),
                format!("Issuer: {}", entry.fields[1]),
                "Unverified: no validated path. File order does not prove a chain.".into(),
            ],
        }
    }
}
fn cell(canvas: &mut Canvas, theme: &Theme, x: i32, y: i32, width: i32, label: &str, active: bool) {
    let width = width.max(0) as u32;
    canvas.fill_rect(
        Rect::new(x, y, width, ROW as u32 - 1),
        if active { theme.accent } else { theme.panel },
    );
    let text: String = label
        .chars()
        .take((width.saturating_sub(10) / 9) as usize)
        .collect();
    draw_text_vcenter(
        canvas,
        &text,
        x + 5,
        y,
        ROW as u32,
        &TextStyle::new(
            FontRole::UiSmall,
            if active {
                theme.text_on_accent
            } else {
                theme.text
            },
        ),
    );
}
impl App for Manager {
    fn window_event(&mut self, event: sunlight_ui::WindowEvent) -> bool {
        matches!(event, sunlight_ui::WindowEvent::Resized { .. })
    }
    fn view(&mut self, canvas: &mut Canvas, theme: &Theme) {
        let width = canvas.width as i32;
        self.width = width;
        self.page = ((canvas.height as i32 / ROW) - 3).max(1) as usize;
        canvas.fill_rect(Rect::new(0, 0, canvas.width, canvas.height), theme.bg);
        if let Some(error) = self.error {
            cell(canvas, theme, 0, 0, width, error, false);
            return;
        }
        if let Some(tab) = self.tab {
            for (index, label) in TABS.iter().enumerate() {
                cell(
                    canvas,
                    theme,
                    width / 4 * index as i32,
                    0,
                    width / 4,
                    label,
                    index == tab,
                )
            }
            if let Some(index) = self.rows.get(self.selected) {
                let mut lines = Vec::new();
                for line in self.details(&self.entries[*index], tab) {
                    let chars: Vec<_> = line.chars().collect();
                    for chunk in chars.chunks(((width - 12) / 10).max(1) as usize) {
                        lines.push(chunk.iter().collect::<String>())
                    }
                }
                self.scroll = self.scroll.min(lines.len().saturating_sub(self.page));
                for (row, line) in lines.iter().skip(self.scroll).take(self.page).enumerate() {
                    cell(canvas, theme, 0, ROW * (row as i32 + 1), width, line, false)
                }
            }
            return;
        }
        cell(
            canvas,
            theme,
            0,
            0,
            width,
            &format!(
                "Search: {}   |   {} certificates   |   Enter to view",
                self.query,
                self.rows.len()
            ),
            false,
        );
        if self.left() > 0 {
            cell(
                canvas,
                theme,
                0,
                ROW,
                158,
                if self.file {
                    "Open file"
                } else {
                    "System Store"
                },
                false,
            );
            cell(
                canvas,
                theme,
                0,
                2 * ROW,
                158,
                if self.file {
                    "  Certificates"
                } else {
                    "  Trusted Roots"
                },
                true,
            );
        }
        for (column, label) in HEADERS.iter().enumerate() {
            let start = self.edge(column);
            let size = self.edge(column + 1) - start;
            cell(
                canvas,
                theme,
                start,
                ROW,
                size,
                label,
                self.sort == Some(column),
            );
            for (row, index) in self
                .rows
                .iter()
                .enumerate()
                .skip(self.first())
                .take(self.page)
            {
                cell(
                    canvas,
                    theme,
                    start,
                    ROW * (2 + (row - self.first()) as i32),
                    size,
                    &self.entries[*index].fields[column],
                    row == self.selected,
                )
            }
        }
        cell(
            canvas,
            theme,
            0,
            canvas.height as i32 - ROW,
            width,
            if self.file {
                "Read only   |   Opening a file does not grant trust."
            } else {
                "Mozilla 1.0.12   |   Read only   |   Install and update unavailable"
            },
            false,
        );
    }
    fn update(&mut self, event: Event) -> bool {
        match event {
            Event::MouseWheel { delta, .. } => self.move_by(-delta.signum() as isize),
            Event::KeyPress {
                keycode,
                pressed: true,
                ..
            } => match keycode {
                0x48 => self.move_by(-1),
                0x50 => self.move_by(1),
                0x01 => {
                    if self.tab.take().is_none() {
                        sunlight_ui::request_close()
                    }
                    self.scroll = 0
                }
                0x1c if !self.rows.is_empty() => self.tab = Some(0),
                0x0f if self.tab.is_some() => {
                    self.tab = Some((self.tab.unwrap_or(0) + 1) % 3);
                    self.scroll = 0
                }
                0x0e if self.tab.is_none() => {
                    self.query.pop();
                    self.filter()
                }
                _ => return false,
            },
            Event::Key(ch) if self.tab.is_none() && !ch.is_control() && self.query.len() < 100 => {
                self.query.push(ch);
                self.filter()
            }
            Event::Click { x, y } if x >= 0 && y >= 0 => {
                if self.tab.is_some() {
                    if y < ROW {
                        let tab = (x / (self.width / 4).max(1)) as usize;
                        self.tab = (tab < 3).then_some(tab);
                        self.scroll = 0
                    }
                } else if x >= self.left() && y >= ROW {
                    if y < 2 * ROW {
                        if let Some(column) = (0..5).find(|column| x < self.edge(column + 1)) {
                            self.reverse = self.sort == Some(column) && !self.reverse;
                            self.sort = Some(column);
                            self.filter()
                        }
                    } else {
                        let row = self.first() + (y / ROW - 2) as usize;
                        if row < self.rows.len() && row < self.first() + self.page {
                            let now = sunlight_ipc::monotonic_millis();
                            if self.last.is_some_and(|(last, time)| {
                                last == row && now.saturating_sub(time) < 450
                            }) {
                                self.tab = Some(0);
                                self.last = None
                            } else {
                                self.last = Some((row, now))
                            }
                            self.selected = row;
                        }
                    }
                }
            }
            _ => return false,
        }
        true
    }
}
pub fn run(path: Option<&[u8]>) {
    let mut app = Manager {
        file: path.is_some(),
        ..Manager::default()
    };
    match path.map_or_else(catalog::roots, load) {
        Ok(entries) => {
            app.entries = entries;
            app.filter();
            if app.file {
                app.tab = Some(0)
            }
        }
        Err(message) => app.error = Some(message),
    }
    if let Some(mut window) = Window::connect(WindowConfig {
        width: 970,
        height: 560,
        title: "Certificate Manager",
        decoration: WindowDecoration::Normal,
    }) {
        window.run(&mut app)
    } else {
        sunlight_libc::exit(1)
    }
}
