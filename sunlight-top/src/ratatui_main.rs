#![no_std]
#![no_main]

use core::fmt::Write;
use ratatui_core::{backend::Backend, layout::Size, terminal::Terminal};
use sunlight_ipc::{
    debug_log, ipc_call_timeout, monotonic_millis, nameserver_lookup_timeout, native_poll,
    CapabilityToken, IpcMsg, NativePollFd, ProcessExit, TzMsg,
};
use sunlight_libc::{
    alloc::{heap_stats, SunlightAlloc},
    Fd,
};
use sunlight_telemetry::{Monitor, PollStatus};
use sunlight_top::{
    backend::{Io, Pty, Wire},
    input::{Decoder, Key},
    view::{Action, Text, View},
};
use sunlight_tui::session::{leave, Native, Session};

#[global_allocator]
static HEAP: SunlightAlloc = SunlightAlloc;
const PERIOD: u64 = 1000;
const ESCAPE_WAIT: u64 = 80;

fn note(args: core::fmt::Arguments<'_>) {
    let mut line = Text::<768>::default();
    if line.write_fmt(args).is_ok() {
        debug_log(line.as_str());
    }
}

#[derive(Default)]
struct Clock {
    cap: Option<CapabilityToken>,
    retry_at: u64,
}
impl Clock {
    fn read(&mut self, now: u64) -> Option<(u8, u8, u8)> {
        if now < self.retry_at {
            return None;
        }
        let local = (|| {
            let cap = self.cap.or_else(|| nameserver_lookup_timeout("tz", 40))?;
            self.cap = Some(cap);
            let reply =
                ipc_call_timeout(cap, IpcMsg::with_label(TzMsg::GET_LOCAL_TIME), 40).ok()?;
            (reply.label == TzMsg::REPLY).then_some(())?;
            sunlight_tz::decode_local_time(&reply.words)
        })();
        if local.is_none() {
            self.cap = None;
            self.retry_at = now.saturating_add(10_000);
        }
        local.map(|value| (value.hour, value.minute, value.second))
    }
}

#[derive(Default)]
struct Counters {
    ticks: usize,
    fresh: usize,
    timed_bytes: usize,
    timed_writes: usize,
    timed_allocs: u64,
    reads: usize,
    waits: usize,
}

fn run(wire: Native) -> Result<(), Io> {
    let mut terminal = Terminal::new(Pty::new(wire))?;
    let mut monitor = Monitor::init().unwrap_or_else(|_| Monitor::unavailable());
    let _session = Session::enter()?;
    let pixels = wire.window_size()?.pixels;
    let mut view = View::for_terminal(pixels.width != 0 && pixels.height != 0);
    let mut clock = Clock::default();
    let mut counts = Counters::default();
    let mut decoder = Decoder::default();
    let mut escape_at = 0;
    let mut deadline = monotonic_millis();
    let mut previous_size = Size::new(0, 0);
    let mut redraw = true;
    let mut manual = false;
    let mut focus_key = None;
    let mut report_on_pause = false;
    let mut last_fresh = None;
    loop {
        let now = monotonic_millis();
        let scheduled = now >= deadline;
        let baseline = if scheduled {
            counts.ticks += 1;
            deadline = now.saturating_add(PERIOD - (now - deadline) % PERIOD);
            Some((terminal.backend().receipt, heap_stats().allocation_count))
        } else {
            None
        };
        if scheduled || redraw {
            let size = terminal.backend().size()?;
            redraw |= size != previous_size;
        }
        if manual || (scheduled && !view.paused) {
            if monitor.poll() == PollStatus::Fresh {
                counts.fresh += 1;
                view.sample(&monitor);
                redraw = true;
                last_fresh = Some(now);
            }
            let current = clock.read(now);
            redraw |= view.clock != current;
            view.clock = current;
            manual = false;
        }
        let stale = last_fresh.is_some_and(|last| now.saturating_sub(last) >= 3500);
        if view.stale != stale && !view.paused {
            view.stale = stale;
            redraw = true;
        }
        if redraw {
            let area = terminal.draw(|frame| view.render(frame, &monitor))?.area;
            let size = Size::new(area.width, area.height);
            if size != previous_size {
                if previous_size == Size::ZERO {
                    let stats = heap_stats();
                    note(format_args!(
                        "TUI01 START allocs={} peak={}\n",
                        stats.allocation_count, stats.high_water_allocated_bytes
                    ));
                }
                previous_size = size;
                note(format_args!("TOP03 FRAME {}x{}\n", size.width, size.height));
            }
        }
        if let Some((before, allocations)) = baseline {
            let after = terminal.backend().receipt;
            counts.timed_bytes += after.bytes - before.bytes;
            counts.timed_writes += after.writes - before.writes;
            counts.timed_allocs += heap_stats().allocation_count - allocations;
        }
        if report_on_pause {
            report(&terminal, &counts, &monitor, "paused");
            report_on_pause = false;
        }
        redraw = false;

        let now = monotonic_millis();
        if decoder.pending() && now >= escape_at {
            focus_key = decoder.expire();
        }
        if let Some(key) = focus_key.take() {
            match view.key(key, &monitor) {
                Action::None => {}
                Action::Redraw => {
                    redraw = true;
                    report_on_pause = key == Key::Char(b' ') && view.paused;
                }
                Action::Refresh => {
                    manual = true;
                    redraw = true;
                }
                Action::Resume => {
                    monitor.rebase_cpu();
                    manual = true;
                    redraw = true;
                }
                Action::Quit => break,
            }
            continue;
        }
        let wake = if decoder.pending() {
            escape_at.min(deadline)
        } else {
            deadline
        };
        if now >= wake {
            continue;
        }
        let mut poll = [NativePollFd {
            fd: 0,
            events: 1,
            revents: 0,
        }];
        counts.waits += 1;
        if native_poll(&mut poll, (wake - now) as i32).map_err(|_| Io)? == 0 {
            continue;
        }
        if poll[0].revents & 1 == 0 {
            break;
        }
        let mut byte = [0];
        counts.reads += 1;
        if sunlight_libc::read(Fd(0), &mut byte).map_err(|_| Io)? == 0 {
            break;
        }
        focus_key = decoder.push(byte[0]);
        escape_at = monotonic_millis().saturating_add(ESCAPE_WAIT);
    }
    report(&terminal, &counts, &monitor, "exit");
    Ok(())
}

fn report(terminal: &Terminal<Pty<Native>>, counts: &Counters, monitor: &Monitor, state: &str) {
    let wire = terminal.backend().receipt;
    let heap = heap_stats();
    let sample = monitor.snapshot();
    note(format_args!(
        "TOP03 STATS state={state} seq={} sample_ns={} ticks={} fresh={} bytes={} writes={} cells={} draws={} empty={} clears={} timed_bytes={} timed_writes={} timed_allocs={} waits={} reads={} allocs={} peak={} capacity={} live={}\n",
        sample.sequence, sample.sample_time_ns, counts.ticks, counts.fresh, wire.bytes, wire.writes,
        wire.cells, wire.draws, wire.empty, wire.clears, counts.timed_bytes, counts.timed_writes,
        counts.timed_allocs, counts.waits, counts.reads, heap.allocation_count,
        heap.high_water_allocated_bytes, heap.heap_capacity, heap.live_allocation_count,
    ));
}

core::arch::global_asm!(
    ".global _start",
    "_start:",
    "and rsp, -16",
    "call {entry}",
    "ud2",
    entry = sym rust_entry,
);

extern "C" fn rust_entry(argc: u64, argv: *const *const u8) -> ! {
    let mut args = [""; 2];
    let count = unsafe { sunlight_libc::crt0::collect_utf8_args(argc, argv, &mut args, 64) };
    let viewport = (count == 2).then(|| parse_viewport(args[1])).flatten();
    if argc > 2 || (count == 2 && viewport.is_none()) {
        let _ = sunlight_libc::write_all(
            Fd(2),
            b"usage: sunlight-top-ratatui [--viewport=COLSxROWS]\r\n",
        );
        ProcessExit::exit(2);
    }
    let result = run(Native(viewport));
    if result.is_err() {
        let _ =
            sunlight_libc::write_all(Fd(2), b"sunlight-top-ratatui: terminal I/O unavailable\r\n");
    }
    ProcessExit::exit(i32::from(result.is_err()))
}

fn parse_viewport(arg: &str) -> Option<Size> {
    let (cols, rows) = arg.strip_prefix("--viewport=")?.split_once('x')?;
    let (cols, rows) = (cols.parse().ok()?, rows.parse().ok()?);
    ((1..=200).contains(&cols) && (1..=70).contains(&rows)).then_some(Size::new(cols, rows))
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo<'_>) -> ! {
    leave();
    debug_log("TOP03 PANIC\n");
    ProcessExit::exit(1)
}
