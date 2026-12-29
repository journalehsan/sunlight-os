//! Uses ordinary client credentials, including under the SSH user PTY.
use super::stdout_write;
use sunlight_media_session::{
    native::Client, probe, Change, Command, Error, Result, Sessions, State,
};

fn hold(bus: &mut Client) -> Result<()> {
    bus.subscribe()?;
    let state = State::default();
    let h = bus.register(&state)?;
    bus.subscribe()?;
    println!(
        "media-test session {} ready, press Enter after restart",
        h.id
    );
    let mut input = [0; 1];
    if sunlight_libc::read(sunlight_libc::STDIN, &mut input).ok() != Some(1) {
        return Err(Error::Invalid);
    }
    let mut change = bus.subscribe();
    if change == Err(Error::Offline) {
        change = bus.subscribe();
    }
    if change? != Change::Joined || bus.take(h.id) != Err(Error::Missing) {
        return Err(Error::Conflict);
    }
    let fresh = bus.register(&state)?;
    if fresh.id == h.id || bus.snapshot(fresh)?.state != state {
        return Err(Error::Conflict);
    }
    println!("media-test rejoined {}", fresh.id);
    bus.unregister(fresh.id)?;
    bus.unsubscribe()
}

pub fn run(args: &[&str]) -> u64 {
    let mut bus = Client::default();
    let result = match args {
        [] => probe::exercise(&mut bus, || {
            sunlight_ipc::monotonic::monotonic_now_ns().unwrap_or(0)
        })
        .map(|times| println!("register, four sends, drain (ns) {:?}", times)),
        ["idle"] => idle(),
        ["hold"] => hold(&mut bus),
        ["inspect", id] => match id.parse::<u64>() {
            Ok(id) if id != 0 => {
                if bus
                    .enumerate(id - 1)
                    .is_ok_and(|h| h.is_none_or(|h| h.id != id))
                    && bus.send(id, Command::Play) == Err(Error::Missing)
                {
                    Ok(())
                } else {
                    Err(Error::Denied)
                }
            }
            _ => Err(Error::Invalid),
        },
        _ => Err(Error::Invalid),
    };
    if let Some(reason) = bus.0.failure {
        println!("transport {:?}", reason);
    }
    println!("media-test {:?}", result);
    if result.is_ok() {
        0
    } else {
        1
    }
}

// Take two stable telemetry samples without waking the broker.
fn idle() -> Result<()> {
    use core::ptr::addr_of;
    use sunlight_telemetry::{TelemetryPage, MAX_PROCESSES, TELEMETRY_MAGIC};
    let page = sunlight_libc::map_telemetry().map_err(|_| Error::Denied)? as *const TelemetryPage;
    let sample = || {
        // SAFETY: the kernel provides a read-only telemetry mapping for this
        // process. Copy individual records under the page sequence counter.
        unsafe {
            if page.is_null() || addr_of!((*page).magic).read_volatile() != TELEMETRY_MAGIC {
                return Err(Error::Invalid);
            }
            for _ in 0..3 {
                let seq = addr_of!((*page).sequence).read_volatile();
                if seq & 1 != 0 {
                    continue;
                }
                let time = addr_of!((*page).sample_time_ns).read_volatile();
                let n = addr_of!((*page).proc_count).read_volatile() as usize;
                let mut found = None;
                for i in 0..n.min(MAX_PROCESSES) {
                    let p = addr_of!((*page).procs[i]).read_volatile();
                    if p.name.starts_with(b"sunbus\0") {
                        found = Some((p.pid, p.generation, time, p.cpu_ticks, p.mem_pages));
                    }
                }
                if seq == addr_of!((*page).sequence).read_volatile() {
                    return found.ok_or(Error::Missing);
                }
            }
        }
        Err(Error::Busy)
    };
    let a = sample()?;
    sunlight_ipc::monotonic::sleep_for_ns(3_000_000_000).map_err(|_| Error::Offline)?;
    let b = sample()?;
    if a.0 != b.0 || a.1 != b.1 || b.2 <= a.2 || b.3 < a.3 {
        return Err(Error::Conflict);
    }
    println!(
        "sunbus pid={} wall_ns={} cpu_ns={} pages={} -> {}",
        a.0,
        b.2 - a.2,
        b.3 - a.3,
        a.4,
        b.4
    );
    Ok(())
}
