use super::stdout_write;
use sunlight_ipc::bus_peer;
use sunlight_media_session::{native::Client, *};

fn show(bus: &mut Client, h: Handle) -> Result<()> {
    let snapshot = bus.snapshot(h)?;
    let image = bus.image(h)?;
    let name = &image[..image.iter().position(|b| *b == 0).unwrap_or(image.len())];
    let fallback = snapshot.identity();
    let (id, display, icon) = sunlight_libc::sunapp_catalog::embedded_brand(name).unwrap_or((
        "",
        fallback.as_str(),
        snapshot.icon(),
    ));
    let s = &snapshot.state;
    let m = &s.metadata;
    println!(
        "{} rev={} {} {} icon={} {:?} {:?}",
        h.id, h.revision, display, id, icon, s.kind, s.status
    );
    println!(
        "track={} title={} artist={} album={} art={:?}",
        m.track, m.title, m.artist, m.album, m.artwork
    );
    println!(
        "position_us={} duration_us={:?} rate={} volume={} shuffle={} repeat={:?}",
        s.position_at(sunlight_ipc::monotonic::monotonic_now_us().unwrap_or(s.sampled_at)),
        m.duration,
        s.rate,
        s.volume,
        s.shuffle,
        s.looping
    );
    println!("{:?}", s.can);
    Ok(())
}

fn list(bus: &mut Client, id: Option<u64>) -> Result<()> {
    let mut after = id.unwrap_or(1).saturating_sub(1);
    for _ in 0..32 {
        let Some(h) = bus.enumerate(after)? else {
            return if id.is_some() {
                Err(Error::Missing)
            } else {
                Ok(())
            };
        };
        if id.is_some_and(|id| id != h.id) {
            return Err(Error::Missing);
        }
        match show(bus, h) {
            Err(Error::Conflict | Error::Missing) => continue,
            other => other?,
        }
        if id.is_some() {
            return Ok(());
        }
        after = h.id;
    }
    Err(Error::Busy)
}

fn watch(bus: &mut Client) -> Result<()> {
    loop {
        let seq = bus_peer::sequence();
        let result = bus.subscribe().and_then(|change| {
            if change != Change::Quiet {
                println!("{:?}", change);
                list(bus, None)?;
            }
            Ok(())
        });
        match result {
            Err(Error::Offline) => {
                // A stale endpoint is discarded by Native. Rediscover once
                // before parking for a broker-ready edge.
                if bus.subscribe() == Err(Error::Offline) {
                    bus_peer::wait(seq);
                } else {
                    list(bus, None)?;
                }
                continue;
            }
            other => other?,
        }
        bus_peer::wait(seq);
    }
}
fn parse<T: core::str::FromStr>(s: &str) -> Result<T> {
    s.parse().map_err(|_| Error::Invalid)
}
fn execute(bus: &mut Client, args: &[&str]) -> Result<()> {
    use Command::*;
    let [op, target, rest @ ..] = args else {
        return match args {
            ["list"] => list(bus, None),
            ["watch"] => watch(bus),
            _ => Err(Error::Invalid),
        };
    };
    let id = parse(target)?;
    let cmd = match (*op, rest) {
        ("status", []) => return list(bus, Some(id)),
        ("play", []) => Play,
        ("pause", []) => Pause,
        ("play-pause", []) => PlayPause,
        ("stop", []) => Stop,
        ("next", []) => Next,
        ("previous", []) => Previous,
        ("seek", [us]) => Seek(parse(us)?),
        ("position", [track, us]) => SetPosition(parse(track)?, parse(us)?),
        ("volume", [v]) => SetVolume(parse(v)?),
        ("shuffle", [v]) => SetShuffle(parse(v)?),
        ("repeat", ["off"]) => SetLoopStatus(LoopStatus::None),
        ("repeat", ["one"]) => SetLoopStatus(LoopStatus::Track),
        ("repeat", ["all"]) => SetLoopStatus(LoopStatus::Playlist),
        _ => return Err(Error::Invalid),
    };
    bus.send(id, cmd)?;
    // The broker revalidates the sender on delivery. Keep this process alive.
    loop {
        let seq = bus_peer::sequence();
        if !bus.pending(id)? {
            return Ok(());
        }
        bus_peer::wait(seq);
    }
}
pub fn run(args: &[&str]) -> u64 {
    match execute(&mut Client::default(), args) {
        Ok(()) => 0,
        Err(e) => {
            println!("media: {:?}", e);
            1
        }
    }
}
