//! Optional dev-only lifecycle probe. Uses a third, hidden session and never
//! writes to either visible shell. Each step runs on a normal event-loop tick.
use super::{Backend, Error, Size, Status, Terminal};
use sunlight_ipc::{debug_log, monotonic_millis};
#[derive(Default)]
pub(super) struct Cycles {
    completed: usize,
    deadline: u64,
    hidden: Option<Terminal<Backend>>,
}
impl Cycles {
    fn sample(&self) {
        let s = sunlight_libc::alloc::heap_stats();
        debug_log(&alloc::format!(
            "[SUNTERM] cycles={} live={} bytes={} failed={} t={}\n",
            self.completed,
            s.live_allocation_count,
            s.requested_user_bytes,
            s.failed_allocation_count,
            monotonic_millis()
        ));
    }
    pub(super) fn step(
        &mut self,
        open: &impl Fn(Size) -> Result<Backend, Error>,
    ) -> Result<bool, Error> {
        let Some(t) = self.hidden.as_mut() else {
            if self.completed % 10 == 0 {
                self.sample()
            }
            if self.completed == 100 {
                return Ok(true);
            }
            let size = Size::new(80, 24, 720, 480);
            let mut session = Terminal::new(open(size)?, size)?;
            session.resize(Size::new(64, 18, 576, 360))?;
            session.resize(size)?;
            session.submit(b"pwd\rexit\r")?;
            self.hidden = Some(session);
            self.deadline = monotonic_millis() + 5000;
            return Ok(false);
        };
        t.pump()?;
        if t.status() == Status::Exited(Some(0)) {
            t.close()?;
            self.hidden = None;
            self.completed += 1;
        } else if monotonic_millis() > self.deadline || t.status() != Status::Running {
            return Err(Error::Transport);
        }
        Ok(false)
    }
}
