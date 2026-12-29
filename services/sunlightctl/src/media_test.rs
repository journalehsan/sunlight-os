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
    println!("media-test {:?}", result);
    if result.is_ok() {
        0
    } else {
        1
    }
}
