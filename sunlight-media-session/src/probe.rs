//! Deterministic provider/controller exercise, shared with the native diagnostic.
use super::*;
fn check(ok: bool) -> Result<()> {
    if ok {
        Ok(())
    } else {
        Err(Error::Invalid)
    }
}
pub fn exercise(bus: &mut impl Sessions, clock: impl Fn() -> u64) -> Result<[u64; 3]> {
    use Command::*;
    let mut s = State {
        metadata: Metadata {
            track: 7,
            title: Text::try_from("آفتاب 🎵").unwrap(),
            duration: Some(9_000_000),
            ..Default::default()
        },
        can: Capabilities {
            control: true,
            play: true,
            pause: true,
            seek: true,
            ..Default::default()
        },
        ..Default::default()
    };
    check(bus.subscribe()? == Change::Joined)?;
    let start = clock();
    let mut h = bus.register(&s)?;
    let registered = clock();
    check(bus.subscribe()? == Change::Event(h, REGISTERED))?;
    let delivered = clock();
    let second = bus.register(&State {
        kind: Kind::Video,
        ..Default::default()
    })?;
    check(bus.enumerate(0)? == Some(h) && bus.enumerate(h.id)? == Some(second))?;
    check(bus.snapshot(h)?.state == s)?;
    bus.subscribe()?;
    check(bus.send(h.id, Next) == Err(Error::Unsupported))?;
    check(bus.send(h.id, SetPosition(3, 0)) == Err(Error::StaleTrack))?;
    let mut control = 0;
    for cmd in [Play, Pause, Seek(123456), Stop] {
        let t = clock();
        bus.send(h.id, cmd)?;
        control += clock() - t;
        let got = bus.take(h.id)?.ok_or(Error::Missing)?;
        check(got == cmd)?;
        let mut mask = PROPERTIES | PLAYBACK;
        match s.resolve(got, 0)? {
            Play => s.status = PlaybackStatus::Playing,
            Pause => s.status = PlaybackStatus::Paused,
            SetPosition(_, x) => {
                s.position = x;
                mask = DISCONTINUITY
            }
            Stop => {
                s.status = PlaybackStatus::Stopped;
                s.position = 0
            }
            _ => return Err(Error::Invalid),
        }
        let old = h;
        h = bus.update(h, &s, mask == DISCONTINUITY)?;
        check(
            bus.subscribe()? == Change::Event(h, mask)
                && bus.snapshot(old) == Err(Error::Conflict)
                && bus.snapshot(h)?.state == s,
        )?;
    }
    s.metadata.title = Text::try_from("نور").unwrap();
    h = bus.update(h, &s, false)?;
    check(bus.subscribe()? == Change::Event(h, PROPERTIES | METADATA))?;
    bus.unregister(h.id)?;
    check(
        bus.snapshot(h) == Err(Error::Missing) && bus.snapshot(second)?.state.kind == Kind::Video,
    )?;
    bus.unsubscribe()?;
    // Deliberately leave the second registration and a subscription for exit cleanup.
    bus.subscribe()?;
    Ok([registered - start, control, delivered - registered])
}
