//! Native pointer gesture only. The child opens a review form, never a transfer.
use super::*;
use std::io::Write;

impl RabbitApp {
    pub(super) fn review_target(&mut self, point: Point) -> Option<String> {
        if self.document_view != DocumentView::Render
            || self.pending_fetch
            || self.navigation_draining
            || self.pdf.is_some()
            || self.render_state.as_ref()?.document_id != self.document_lifecycle.generation()
            || !self.document_rect().contains(point)
        {
            return None;
        }
        let base = ParsedUrl::parse(&self.navigation_url).ok()?;
        let canvas = self.document_canvas();
        let RenderInteraction::Link {
            resolved_url: Some(target),
            ..
        } = canvas.hit_test(point)?.interaction.as_ref()?
        else {
            return None;
        };
        let parsed = sunlight_fetch::managed::source(target).ok()?;
        meta_refresh::same_origin(&base, &parsed).then(|| target.clone())
    }

    pub(super) fn review_download(&mut self, point: Point) -> bool {
        let Some(url) = self.review_target(point) else {
            return false;
        };
        let Some(path) = std::env::var_os("SUNLIGHT_DOWNLOADS_BIN")
            .map(std::path::PathBuf::from)
            .filter(|p| p.is_absolute())
        else {
            self.status = "Download Manager unavailable".into();
            return true;
        };
        use std::sync::atomic::{AtomicBool, Ordering};
        static REVIEW_OPEN: AtomicBool = AtomicBool::new(false);
        if REVIEW_OPEN.swap(true, Ordering::AcqRel) {
            self.status = "Finish the open download review first".into();
            return true;
        }
        std::thread::spawn(move || {
            use std::process::{Command, Stdio};
            if let Ok(mut child) = Command::new(path)
                .arg("--review")
                .stdin(Stdio::piped())
                .spawn()
            {
                if let Some(mut pipe) = child.stdin.take() {
                    let _ = pipe.write_all(url.as_bytes());
                }
                let _ = child.wait();
            }
            REVIEW_OPEN.store(false, Ordering::Release);
        });
        true
    }
}

#[test]
fn download_review_is_current_document_same_origin_only() {
    use std::{io::Read, net::TcpListener};
    for (link, allowed) in [
        ("/report.bin", true),
        ("https://other.test/report.bin", false),
        ("file:///etc/passwd", false),
        ("/report?token=private", false),
    ] {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/", listener.local_addr().unwrap());
        let server = std::thread::spawn(move || {
            let (mut client, _) = listener.accept().unwrap();
            let mut buf = [0; 4096];
            assert!(client.read(&mut buf).unwrap() > 0);
            let html = format!("<html><body><a href='{link}'>Get file</a></body></html>");
            write!(client,"HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{html}",html.len()).unwrap();
        });
        let mut app = RabbitApp::new(Some(&url));
        app.perform_fetch_sync();
        server.join().unwrap();
        let r = app.document_rect();
        let point = (r.y..r.y + 100)
            .flat_map(|y| (r.x..r.x + 200).map(move |x| Point::new(x, y)))
            .find(|&p| {
                app.document_canvas()
                    .hit_test(p)
                    .is_some_and(|o| matches!(o.interaction, Some(RenderInteraction::Link { .. })))
            })
            .unwrap();
        assert_eq!(
            app.review_target(point),
            allowed.then(|| format!("{url}report.bin"))
        );
        app.document_lifecycle.begin_navigation();
        assert!(app.review_target(point).is_none());
    }
}
