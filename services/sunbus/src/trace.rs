//! Opt-in qualification only. No payloads, session identifiers or key data.
use core::fmt::{self, Write};

pub(super) fn clock() -> Option<u64> {
    option_env!("SUNLIGHT_SUNBUS_TRACE").and_then(|_| sunlight_ipc::monotonic_now_ns().ok())
}

struct Line([u8; 144], usize);
impl Write for Line {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        let end = self.1 + text.len();
        self.0
            .get_mut(self.1..end)
            .ok_or(fmt::Error)?
            .copy_from_slice(text.as_bytes());
        self.1 = end;
        Ok(())
    }
}
pub(super) fn record(operation: &str, revision: u64, start: Option<u64>) {
    let (Some(begin), Some(end)) = (start, clock()) else {
        return;
    };
    let mut line = Line([0; 144], 0);
    let pid = sunlight_ipc::getpid();
    if writeln!(
        line,
        "[SUNBUS-TRACE] {operation} {pid} {revision} {begin} {end}"
    )
    .is_ok()
    {
        sunlight_ipc::debug_log(core::str::from_utf8(&line.0[..line.1]).unwrap_or(""));
    }
}
