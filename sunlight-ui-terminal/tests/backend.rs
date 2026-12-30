use sunlight_ui_terminal::{backend::TerminalSession, Error, PollState, Size, TerminalBackend};
#[derive(Default)]
struct Fake {
    data: Vec<u8>,
    size: (u16, u16),
    signals: usize,
    closed: bool,
}
impl TerminalBackend for Fake {
    fn write_input(&mut self, data: &[u8]) -> Result<usize, Error> {
        self.data.extend(data);
        Ok(data.len())
    }
    fn resize(&mut self, x: u16, y: u16) -> Result<(), Error> {
        self.size = (x, y);
        Ok(())
    }
    fn interrupt(&mut self) -> Result<(), Error> {
        self.signals += 1;
        Ok(())
    }
    fn close(&mut self) -> Result<(), Error> {
        self.closed = true;
        Ok(())
    }
    fn poll(&mut self, out: &mut dyn FnMut(&[u8])) -> Result<PollState, Error> {
        if !self.data.is_empty() {
            out(&self.data);
            self.data.clear()
        }
        Ok(if self.closed {
            PollState::Eof { exit_status: 7 }
        } else {
            PollState::Pending
        })
    }
}
#[test]
fn round_trip_resize_interrupt_close_sticky_eof() {
    let size = Size {
        columns: 80,
        rows: 24,
        pixel_width: 0,
        pixel_height: 0,
    };
    let mut t = TerminalSession::new(Fake::default(), size).unwrap();
    t.submit(b"x").unwrap();
    t.pump().unwrap();
    t.pump().unwrap();
    assert_eq!(t.core().cell(0, 0).ch, 'x');
    t.resize(Size {
        columns: 90,
        ..size
    })
    .unwrap();
    t.interrupt().unwrap();
    assert_eq!((t.backend().size, t.backend().signals), ((90, 24), 1));
    t.close().unwrap();
    t.close().unwrap();
    assert!(t.backend().closed);
    let mut f = Fake::default();
    f.close().unwrap();
    f.close().unwrap();
    for _ in 0..2 {
        assert_eq!(
            f.poll(&mut |_| panic!()),
            Ok(PollState::Eof { exit_status: 7 })
        )
    }
}
#[test]
fn view_is_transport_independent() {
    for token in include_str!("../src/view.rs").split(|c: char| !c.is_alphanumeric() && c != '_') {
        let name = token.to_ascii_lowercase();
        assert!(
            !name.contains("syscall")
                && !name.starts_with("pty")
                && !name.contains("ptybackend")
                && !matches!(
                    name.as_str(),
                    "libc" | "sunlight_libc" | "ipc_call" | "sunlight_ipc"
                ),
            "{token}"
        );
    }
}

#[test]
fn ctrl_c_is_a_single_event_without_input_bytes() {
    use sunlight_ui::{Event, Rect};
    use sunlight_ui_terminal::TerminalView;
    let mut view = TerminalView::new(None);
    view.set_focus(true);
    let mut t =
        TerminalSession::new(Fake::default(), view.layout(Rect::new(0, 0, 800, 400))).unwrap();
    for pressed in [true, false] {
        view.update(
            Event::key_press(0x2e, pressed, false, true, false, false),
            &mut t,
        )
        .unwrap();
    }
    assert_eq!(t.backend().signals, 1);
    assert_eq!(t.pending(), 0);
}

#[cfg(all(target_os = "linux", feature = "hosted"))]
#[test]
fn explicit_interrupt_signals_the_pty_foreground_group() {
    use sunlight_ui_terminal::{hosted::LinuxPtyBackend, Status};
    let size = Size::new(80, 24, 0, 0);
    let backend = LinuxPtyBackend::spawn(
        std::process::Command::new("/bin/sh")
            .args(["-c", "trap 'exit 42' INT; echo ready; read line"]),
        size,
    )
    .unwrap();
    let mut session = TerminalSession::new(backend, size).unwrap();
    let end = std::time::Instant::now() + std::time::Duration::from_secs(3);
    let mut signalled = false;
    while session.status() == Status::Running {
        session.pump().unwrap();
        if !signalled && session.core().cell(0, 0).ch == 'r' {
            session.interrupt().unwrap();
            signalled = true;
        }
        assert!(std::time::Instant::now() < end);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    assert_eq!(session.status(), Status::Exited(Some(42)));
}
