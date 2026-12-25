use super::*;
use std::sync::mpsc;
use sunlight_docserv::{
    client::{platform_client, DocClient},
    ipc::DocRequest,
    page,
};
use sunlight_ui::image::RgbaImage;

impl RabbitApp {
    pub(super) fn open_address(&mut self, record: bool) {
        let address = self.url_input.value().trim().to_owned();
        let Some(path) = rappid_rabbit::launch_url::local_pdf(&address) else {
            return self.start_fetch(record);
        };
        if self.fetch_slots.is_none() && (self.pending_fetch || self.navigation_draining) {
            return;
        }
        self.start_fetch(record);
        self.pending_fetch = false;
        self.submitted_address = None;
        self.begin_internal_navigation_session(&address);
        self.tab_title = path.rsplit('/').next().unwrap_or("PDF").into();
        self.pdf = Some(PdfTab::open(path.into()));
        self.navigation_url = address;
        self.source = SourceContent::Placeholder("Local PDF");
        self.status = "Local PDF".into();
    }
}

struct Page {
    index: u32,
    count: u32,
    image: RgbaImage,
}
pub(super) struct PdfTab {
    requests: mpsc::Sender<u32>,
    results: mpsc::Receiver<anyhow::Result<Page>>,
    page: Option<Page>,
    pending: bool,
    error: Option<String>,
}

fn worker(
    path: String,
    requests: mpsc::Receiver<u32>,
    results: &mpsc::Sender<anyhow::Result<Page>>,
) -> anyhow::Result<()> {
    let mut client = platform_client()?;
    let (handle, count) = page::open(&mut client, path.into())?;
    let outcome = (|| -> anyhow::Result<()> {
        for index in requests {
            let (width, height) = page::dimensions(&mut client, handle, index)?;
            let scale = (1200.0 / width.max(height)).min(4.0);
            let bitmap = page::render(&mut client, handle, index, scale)?;
            let pixels = bitmap
                .data
                .chunks_exact(bitmap.stride as usize)
                .flat_map(|row| {
                    row[..bitmap.width as usize * 4]
                        .chunks_exact(4)
                        .map(|pixel| u32::from_le_bytes([pixel[0], pixel[1], pixel[2], pixel[3]]))
                })
                .collect();
            let image = RgbaImage {
                width: bitmap.width,
                height: bitmap.height,
                pixels,
            };
            if results
                .send(Ok(Page {
                    index,
                    count,
                    image,
                }))
                .is_err()
            {
                break;
            }
        }
        Ok(())
    })();
    let _ = client.request(DocRequest::Close { handle });
    outcome
}

impl PdfTab {
    fn open(path: String) -> Self {
        let (requests, rx) = mpsc::channel();
        let (tx, results) = mpsc::channel();
        let _ = requests.send(0);
        let _ = std::thread::Builder::new()
            .stack_size(4 * 1024 * 1024)
            .spawn(move || {
                if let Err(error) = worker(path, rx, &tx) {
                    let _ = tx.send(Err(error));
                }
            });
        Self {
            requests,
            results,
            page: None,
            pending: true,
            error: None,
        }
    }
    pub(super) fn poll(&mut self) -> bool {
        if !self.pending {
            return false;
        }
        match self.results.try_recv() {
            Ok(Ok(page)) => self.page = Some(page),
            Ok(Err(error)) => self.error = Some(format!("Cannot display PDF: {error}")),
            Err(mpsc::TryRecvError::Empty) => return false,
            Err(_) => self.error = Some("PDF rendering worker stopped".into()),
        }
        self.pending = false;
        true
    }
    fn controls(bounds: Rect) -> [Rect; 2] {
        [8, 110].map(|offset| Rect::new(bounds.x + offset, bounds.y + 5, 96, 28))
    }
    pub(super) fn update(&mut self, event: Event, bounds: Rect) -> bool {
        let Some(page) = &self.page else { return false };
        if self.pending || self.error.is_some() {
            return false;
        }
        let next = match event {
            Event::Click { x, y } => Self::controls(bounds)
                .iter()
                .position(|rect| rect.contains(Point::new(x, y)))
                .map(|index| index == 1),
            Event::KeyPress {
                keycode,
                pressed: true,
                ctrl: false,
                alt: false,
                ..
            } => match keycode {
                0x4b | 0x49 => Some(false),
                0x4d | 0x51 => Some(true),
                _ => None,
            },
            _ => None,
        };
        let Some(next) = next else { return false };
        let target = if next {
            page.index + 1
        } else {
            page.index.saturating_sub(1)
        };
        if target < page.count && target != page.index {
            self.pending = true;
            let _ = self.requests.send(target);
        }
        true
    }
    pub(super) fn draw(&self, canvas: &mut Canvas, theme: &Theme, bounds: Rect) {
        if let Some(message) = &self.error {
            canvas.draw_text(bounds.x + 12, bounds.y + 18, message, theme.text);
            return;
        }
        let Some(page) = &self.page else {
            canvas.draw_text(bounds.x + 12, bounds.y + 18, "Opening PDF...", theme.text);
            return;
        };
        for (rect, label) in Self::controls(bounds).into_iter().zip(["Previous", "Next"]) {
            Button::secondary(rect, label)
                .with_font(&F_UI)
                .draw(canvas, theme);
        }
        canvas.draw_text(
            bounds.x + 218,
            bounds.y + 14,
            &format!("Page {} of {}", page.index + 1, page.count),
            theme.text,
        );
        let image = &page.image;
        let height = bounds.h.saturating_sub(44);
        let scale = (bounds.w as f32 / image.width as f32).min(height as f32 / image.height as f32);
        let width = (image.width as f32 * scale) as u32;
        let drawn = (image.height as f32 * scale) as u32;
        if width > 0 && drawn > 0 {
            canvas.draw_rgba_image(
                image,
                Rect::new(
                    bounds.x + (bounds.w.saturating_sub(width) / 2) as i32,
                    bounds.y + 40,
                    width,
                    drawn,
                ),
            );
        }
    }
}
