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
