//! Explicit, headless proof using the normal controller and built-in WAV.
use super::{builtin_entry, MelodyMediaController, PlaybackState, ProcessExit};
use alloc::format;
use sunlight_ipc::monotonic::{monotonic_now_us, sleep_for_ns};
use sunlight_media_session::{native::Client, *};

fn report(text: &str) {
    let _ = sunlight_libc::write_all(sunlight_libc::STDOUT, text.as_bytes());
    sunlight_ipc::debug_log(text);
}
fn sample(player: &mut MelodyMediaController) -> Result<State> {
    player.refresh();
    let v = player.view();
    report(&format!(
        "[session] {:?} {} ms {:?}\n",
        v.playback_state, v.position_ms, v.error
    ));
    if !v.controls().play_pause {
        return Err(Error::Busy);
    }
    Ok(State {
        status: match v.playback_state {
            PlaybackState::Playing => PlaybackStatus::Playing,
            PlaybackState::Paused => PlaybackStatus::Paused,
            _ => PlaybackStatus::Stopped,
        },
        metadata: Metadata {
            track: 1,
            title: Text::try_from(builtin_entry().display_title.as_str())
                .map_err(|_| Error::Invalid)?,
            duration: v.duration_ms.map(|x| x as i64 * 1000),
            ..Default::default()
        },
        position: v.position_ms as i64 * 1000,
        sampled_at: monotonic_now_us().map_err(|_| Error::Offline)?,
        volume: v.volume as f64 / 100.,
        can: Capabilities {
            control: true,
            play: true,
            pause: true,
            seek: v.controls().seek,
            ..Default::default()
        },
        ..Default::default()
    })
}
fn exercise() -> Result<()> {
    use Command::*;
    let mut player = MelodyMediaController::new();
    player
        .open_paused(&builtin_entry().path)
        .map_err(|_| Error::Invalid)?;
    let settle = || sleep_for_ns(450_000_000).map_err(|_| Error::Offline);
    settle()?;
    let mut state = sample(&mut player)?;
    let mut bus: Client = Default::default();
    let mut h = match bus.register(&state) {
        Err(Error::Offline) => {
            report("[session] SunBus unavailable, exercising local playback\n");
            player.play_pause().map_err(|_| Error::Busy)?;
            settle()?;
            let first = sample(&mut player)?;
            settle()?;
            let second = sample(&mut player)?;
            if second.status != PlaybackStatus::Playing || second.position <= first.position {
                return Err(Error::Conflict);
            }
            player.stop().map_err(|_| Error::Busy)?;
            settle()?;
            if sample(&mut player)?.status != PlaybackStatus::Stopped {
                return Err(Error::Conflict);
            }
            report("[session] local playback advanced and stopped\n");
            return Err(Error::Offline);
        }
        result => result?,
    };
    for (command, expected) in [
        (Play, PlaybackStatus::Playing),
        (Pause, PlaybackStatus::Paused),
        (
            SetPosition(1, state.metadata.duration.ok_or(Error::Invalid)? / 2),
            PlaybackStatus::Paused,
        ),
        (Play, PlaybackStatus::Playing),
        (Stop, PlaybackStatus::Stopped),
    ] {
        bus.send(h.id, command)?;
        let received = bus.take(h.id)?.ok_or(Error::Missing)?;
        let live = sample(&mut player)?;
        let action = live.resolve(received, live.sampled_at)?;
        match action {
            Play if !player.shows_pause() => player.play_pause(),
            Pause if player.shows_pause() => player.play_pause(),
            SetPosition(_, x) if Some(x * 2) == live.metadata.duration => player.commit_seek(50),
            Stop => player.stop(),
            _ => return Err(Error::Unsupported),
        }
        .map_err(|_| Error::Busy)?;
        settle()?;
        state = sample(&mut player)?;
        let seeked = matches!(action, SetPosition(..));
        if state.status != expected
            || (command == Play && state.position <= live.position)
            || (seeked
                && (player.interaction().seek_commit_pending
                    || Some(state.position * 2) != state.metadata.duration))
        {
            return Err(Error::Conflict);
        }
        h = bus.update(h, &state, seeked)?;
        if bus.snapshot(h)?.state != state {
            return Err(Error::Conflict);
        }
    }
    bus.unregister(h.id)
}
pub fn run() -> ! {
    let result = exercise();
    report(&format!("[session] {:?}\n", result));
    ProcessExit::exit(if result.is_ok() { 0 } else { 1 })
}
