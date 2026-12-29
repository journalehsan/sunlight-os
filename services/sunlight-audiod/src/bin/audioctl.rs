//! audioctl — CLI for audiod (`audio.v1`).

#![no_std]
#![no_main]

use core::fmt::Write;
use sunlight_audio::SystemSound;
use sunlight_audiod::{
    AudioClient, AudioClientError, CaptureClient, DEFAULT_TONE_HZ, DEFAULT_TONE_MS,
};
use sunlight_ipc::{monotonic_millis, process_yield, ProcessExit};

const MAX_ARGS: usize = 16;

fn stdout_write(s: &str) {
    let mut data = s.as_bytes();
    while !data.is_empty() {
        match sunlight_libc::write(sunlight_libc::STDOUT, data) {
            Ok(n) if n > 0 => data = &data[n..],
            _ => break,
        }
    }
}

macro_rules! println {
    ($($arg:tt)*) => {{
        let mut buf = heapless::String::<512>::new();
        let _ = write!(&mut buf, $($arg)*);
        stdout_write(&buf);
        stdout_write("\n");
    }};
}

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    println!("audioctl: PANIC");
    ProcessExit::exit(101);
}

#[no_mangle]
pub extern "C" fn _start(argc: u64, argv: *const *const u8) -> ! {
    let mut storage = [""; MAX_ARGS];
    let count = unsafe { collect_args(argc, argv, &mut storage) };
    let args = &storage[..count];
    let client = AudioClient::new();
    let sub = args.get(1).copied().unwrap_or("status");
    let code = match sub {
        "status" => match client.snapshot() {
            Ok(snap) => {
                println!("device: {}", snap.device_name());
                println!("state: {}", snap.state_label());
                println!("volume: {}%", snap.volume);
                println!("muted: {}", if snap.muted { "yes" } else { "no" });
                if let Some(fmt) = snap.format() {
                    println!(
                        "format: {} Hz {}-bit {}ch",
                        fmt.sample_rate_hz, fmt.bits_per_sample, fmt.channels
                    );
                }
                if snap.vendor_id != 0 {
                    println!("pci: {:04x}:{:04x}", snap.vendor_id, snap.device_id);
                }
                println!("underruns: {}", snap.underruns);
                println!("frames: {}", snap.frames_played);
                println!(
                    "system sounds: {}",
                    if snap.system_sounds_enabled {
                        "enabled"
                    } else {
                        "disabled"
                    }
                );
                println!("system sounds volume: {}%", snap.system_sounds_volume);
                println!("system sound queue: {}", snap.system_sound_queue_len);
                0
            }
            Err(err) => {
                println!("audioctl: {}", error_label(err));
                1
            }
        },
        "volume" => {
            if args.len() >= 3 {
                match parse_u8(args[2]) {
                    Some(v) if v <= 100 => match client.set_volume(v) {
                        Ok(snap) => {
                            println!("volume: {}%", snap.volume);
                            0
                        }
                        Err(err) => {
                            println!("audioctl: {}", error_label(err));
                            1
                        }
                    },
                    _ => {
                        println!("Usage: audioctl volume [0-100]");
                        1
                    }
                }
            } else {
                match client.snapshot() {
                    Ok(snap) => {
                        println!("{}", snap.volume);
                        0
                    }
                    Err(err) => {
                        println!("audioctl: {}", error_label(err));
                        1
                    }
                }
            }
        }
        "mute" => match client.set_mute(true) {
            Ok(_) => {
                println!("muted");
                0
            }
            Err(err) => {
                println!("audioctl: {}", error_label(err));
                1
            }
        },
        "unmute" => match client.set_mute(false) {
            Ok(_) => {
                println!("unmuted");
                0
            }
            Err(err) => {
                println!("audioctl: {}", error_label(err));
                1
            }
        },
        "pressure" | "stress" | "streams" | "watch" | "gain" | "stream-mute" | "exercise" => {
            match mixer_command(&client, args) {
                Ok(()) => 0,
                Err(e) => {
                    println!("audioctl: {:?}", e);
                    1
                }
            }
        }
        "lease-test" => match lease_test(&client) {
            Ok(()) => 0,
            Err(error) => {
                println!("lease-test failed: {:?}", error);
                1
            }
        },
        "test" => match client.play_tone(DEFAULT_TONE_HZ, DEFAULT_TONE_MS) {
            Ok(()) => {
                println!("playing {} Hz for {} ms", DEFAULT_TONE_HZ, DEFAULT_TONE_MS);
                0
            }
            Err(err) => {
                println!("audioctl: {}", error_label(err));
                1
            }
        },
        "capture" => capture_diagnostic(),
        "system-on" => match client.set_system_sounds_enabled(true) {
            Ok(_) => {
                println!("system sounds enabled");
                0
            }
            Err(err) => {
                println!("audioctl: {}", error_label(err));
                1
            }
        },
        "system-off" => match client.set_system_sounds_enabled(false) {
            Ok(_) => {
                println!("system sounds disabled");
                0
            }
            Err(err) => {
                println!("audioctl: {}", error_label(err));
                1
            }
        },
        "system-volume" => match args.get(2).and_then(|value| parse_u8(value)) {
            Some(value) if value <= 100 => match client.set_system_sounds_volume(value) {
                Ok(snapshot) => {
                    println!("system sounds volume: {}%", snapshot.system_sounds_volume);
                    0
                }
                Err(err) => {
                    println!("audioctl: {}", error_label(err));
                    1
                }
            },
            _ => {
                println!("Usage: audioctl system-volume [0-100]");
                1
            }
        },
        "preview" => match args.get(2).and_then(|name| parse_system_sound(name)) {
            Some(sound) => match client.preview_system_sound(sound) {
                Ok(()) => {
                    println!("previewing {}", sound.label());
                    0
                }
                Err(err) => {
                    println!("audioctl: {}", error_label(err));
                    1
                }
            },
            None => {
                println!(
                    "Usage: audioctl preview <notification|message|success|warning|error|question|critical|device-connected|device-disconnected|volume-changed>"
                );
                1
            }
        },
        _ => {
            println!(
                "Usage: audioctl <status|volume|mute|unmute|test|capture|system-on|system-off|system-volume|preview>"
            );
            println!("  audioctl status");
            println!("  audioctl volume");
            println!("  audioctl volume 50");
            println!("  audioctl mute");
            println!("  audioctl unmute");
            println!("  audioctl test");
            println!("  audioctl lease-test");
            println!("  audioctl pressure | stress COUNT PAGES | streams | watch | gain SERVICE ID PERCENT | stream-mute SERVICE ID 0/1 | exercise RATE CHANNELS PAGES CYCLES");
            println!("  audioctl capture");
            println!("  audioctl system-on");
            println!("  audioctl system-off");
            println!("  audioctl system-volume 60");
            println!("  audioctl preview warning");
            1
        }
    };
    ProcessExit::exit(code);
}

fn capture_diagnostic() -> i32 {
    let mut capture = CaptureClient::new();
    let opened = match capture.open() {
        Ok(status) => status,
        Err(error) => {
            println!("capture: open failed: {:?}", error);
            return 1;
        }
    };
    println!(
        "capture: {} Hz, {}-bit, {} channels, S16LE",
        opened.rate_hz, opened.bits, opened.channels
    );
    if let Err(error) = capture.start() {
        println!("capture: start failed: {:?}", error);
        let _ = capture.close();
        return 1;
    }
    sunlight_ipc::debug_log("[CAPTURE] diagnostic started");
    let mut pcm = [0u8; 4096];
    let mut min = i16::MAX;
    let mut max = i16::MIN;
    let mut frames = 0u64;
    let start = monotonic_millis();
    let mut final_status = opened;
    let mut observed_peak = 0u16;
    while monotonic_millis().saturating_sub(start) < 3_000 {
        match capture.read(&mut pcm) {
            Ok(status) => {
                if status.bytes_read != 0 {
                    for pair in pcm[..status.bytes_read].chunks_exact(2) {
                        let sample = i16::from_le_bytes([pair[0], pair[1]]);
                        min = min.min(sample);
                        max = max.max(sample);
                    }
                    frames += status.bytes_read as u64 / 4;
                }
                final_status = status;
                observed_peak = observed_peak.max(status.peak);
            }
            Err(error) => {
                println!("capture: read failed: {:?}", error);
                let _ = capture.stop();
                let _ = capture.close();
                return 1;
            }
        }
        process_yield();
    }
    let _ = capture.stop();
    let _ = capture.close();
    println!(
        "capture: frames={} completions={} dropped_buffers={} dropped_frames={} min={} max={} peak={}",
        frames,
        final_status.completed_buffers,
        final_status.dropped_buffers,
        final_status.dropped_buffers.saturating_mul(1024),
        if frames == 0 { 0 } else { min },
        if frames == 0 { 0 } else { max },
        observed_peak
    );
    let mut log = heapless::String::<256>::new();
    let _ = write!(
        &mut log,
        "[CAPTURE] frames={} completions={} dropped_buffers={} dropped_frames={} min={} max={} peak={}",
        frames,
        final_status.completed_buffers,
        final_status.dropped_buffers,
        final_status.dropped_buffers.saturating_mul(1024),
        if frames == 0 { 0 } else { min },
        if frames == 0 { 0 } else { max },
        observed_peak
    );
    sunlight_ipc::debug_log(&log);
    if frames == 0 || (min == 0 && max == 0) {
        1
    } else {
        0
    }
}

fn parse_system_sound(name: &str) -> Option<SystemSound> {
    match name {
        "notification" => Some(SystemSound::Notification),
        "message" => Some(SystemSound::Message),
        "success" => Some(SystemSound::Success),
        "warning" => Some(SystemSound::Warning),
        "error" => Some(SystemSound::Error),
        "question" => Some(SystemSound::Question),
        "critical" => Some(SystemSound::Critical),
        "device-connected" => Some(SystemSound::DeviceConnected),
        "device-disconnected" => Some(SystemSound::DeviceDisconnected),
        "volume-changed" => Some(SystemSound::VolumeChanged),
        _ => None,
    }
}

fn error_label(err: AudioClientError) -> &'static str {
    match err {
        AudioClientError::ServiceUnavailable => "audiod not running",
        AudioClientError::Timeout => "timeout",
        AudioClientError::Transport => "ipc failure",
        AudioClientError::Unavailable => "no audio output device available",
        AudioClientError::BadRequest => "bad request",
        AudioClientError::InvalidFormat => "invalid sample format",
        AudioClientError::Overflow => "buffer too large",
        AudioClientError::DeviceFailed => "device failed",
    }
}

fn parse_u8(s: &str) -> Option<u8> {
    let mut n: u16 = 0;
    if s.is_empty() {
        return None;
    }
    for b in s.bytes() {
        if !b.is_ascii_digit() {
            return None;
        }
        n = n.saturating_mul(10).saturating_add((b - b'0') as u16);
        if n > 255 {
            return Some(255);
        }
    }
    Some(n as u8)
}

unsafe fn collect_args<'a>(argc: u64, argv: *const *const u8, out: &mut [&'a str]) -> usize {
    let n = (argc as usize).min(out.len());
    let mut count = 0;
    let mut i = 0;
    while i < n {
        let ptr = unsafe { *argv.add(i) };
        if ptr.is_null() {
            break;
        }
        let mut len = 0usize;
        while unsafe { *ptr.add(len) } != 0 && len < 64 {
            len += 1;
        }
        out[count] =
            unsafe { core::str::from_utf8_unchecked(core::slice::from_raw_parts(ptr, len)) };
        count += 1;
        i += 1;
    }
    count
}

// Exercise the actual service and DMA cursor with a short silent buffer.
// An error exits this process, exercising incarnation-based retirement.
fn lease_test(client: &AudioClient) -> Result<(), AudioClientError> {
    let first = client.acquire_pcm()?;
    if !matches!(client.acquire_pcm(), Err(AudioClientError::Overflow)) {
        return Err(AudioClientError::Transport);
    }
    client.release_pcm(first)?;
    let next = client.acquire_pcm()?;
    if first == next || !matches!(client.release_pcm(first), Err(AudioClientError::BadRequest)) {
        return Err(AudioClientError::Transport);
    }
    let started = monotonic_millis();
    let mut status = client.submit_chunk(&[0; 4096], Some(next))?;
    while status.consumed_frames < 1024 {
        if monotonic_millis().saturating_sub(started) > 3000 {
            return Err(AudioClientError::Timeout);
        }
        process_yield();
        status = client.stream_status()?;
    }
    if status.submitted_frames != 1024 || status.buffered_frames != 0 {
        return Err(AudioClientError::Transport);
    }
    client.release_pcm(next)?;
    println!("lease-test conflict rejected, stale release rejected, accepted={} consumed={} outstanding={} elapsed_ms={}",
        status.submitted_frames, status.consumed_frames, status.buffered_frames,
        monotonic_millis().saturating_sub(started));
    Ok(())
}

fn mixer_command(c: &AudioClient, args: &[&str]) -> Result<(), AudioClientError> {
    use sunlight_audiod::{lease::Lease, mixer::*};
    let number = |i: usize| {
        args.get(i)
            .and_then(|v| v.parse::<u64>().ok())
            .ok_or(AudioClientError::BadRequest)
    };
    match args[1] {
        "gain" | "stream-mute" => {
            return c.control_stream(
                Lease {
                    service: number(2)?,
                    sequence: number(3)?,
                },
                if args[1] == "gain" { GAIN } else { MUTE },
                number(4)?,
            )
        }
        "pressure" => {
            let k = c.open_s16(48000, 2)?;
            let page = [0; 4096];
            // Exercise service validation separately from client length checks.
            use sunlight_ipc::{AudiodMsg as M, IpcMsg};
            let endpoint = sunlight_ipc::nameserver_lookup_timeout("audiod", 80)
                .ok_or(AudioClientError::ServiceUnavailable)?;
            let (_, token) = sunlight_ipc::shm_alloc().map_err(|_| AudioClientError::Transport)?;
            let invalid = IpcMsg::with_label(M::SUBMIT_PCM)
                .word(0, 4097)
                .word(1, k.service)
                .word(2, k.sequence)
                .with_cap(0, token);
            let result = sunlight_ipc::ipc_call_timeout(endpoint, invalid, 80);
            let _ = sunlight_ipc::shm_free(token);
            if !matches!(result,Ok(r) if r.label==M::ERROR && r.words[0]==M::ERR_OVERFLOW) {
                return Err(AudioClientError::Transport);
            }
            c.submit_at(k, 0, &page)?;
            if !matches!(c.submit_at(k, 0, &page), Err(AudioClientError::BadRequest)) {
                return Err(AudioClientError::Transport);
            }
            println!("oversize rejected, replay rejected");
            c.control_stream(k, PAUSE, 0)?;
            let mut accepted = 0;
            for _ in 0..=16 {
                match c.submit_chunk(&page, Some(k)) {
                    Ok(_) => accepted += 1,
                    Err(AudioClientError::Overflow) => break,
                    Err(e) => return Err(e),
                }
            }
            if c.mixer_info(k, 0)?[3] != 65536 {
                return Err(AudioClientError::Transport);
            }
            for _ in 0..100 {
                if !matches!(
                    c.submit_chunk(&page, Some(k)),
                    Err(AudioClientError::Overflow)
                ) {
                    return Err(AudioClientError::Transport);
                }
            }
            c.control_stream(k, FLUSH, 0)?;
            if c.stream_status()?.buffered_frames != 0 {
                return Err(AudioClientError::Transport);
            }
            c.release_pcm(k)?;
            println!(
                "paused writes={} queue=65536 overflow=100 flush=0 released",
                accepted
            );
            return Ok(());
        }
        "stress" => {
            let count = number(2)? as usize;
            if !(1..=LIMIT).contains(&count) || !(1..=100000).contains(&number(3)?) {
                return Err(AudioClientError::BadRequest);
            }
            let mut children = [0; LIMIT];
            let mut failed = false;
            for (i, pid) in children[..count].iter_mut().enumerate() {
                let (rate, ch) = if i % 2 == 0 {
                    (b"48000", b"2")
                } else {
                    (b"44100", b"1")
                };
                match sunlight_libc::spawn(
                    b"/bin/audioctl",
                    &[b"audioctl", b"exercise", rate, ch, args[3].as_bytes(), b"1"],
                    None,
                ) {
                    Ok(child) => *pid = child,
                    Err(_) => {
                        failed = true;
                        break;
                    }
                }
            }
            let _ = sunlight_ipc::sleep_for_ns(200000000);
            let _ = mixer_command(c, &["audioctl", "streams"]);
            let mut after = 0;
            for _ in 0..count {
                let Ok(Some((key, pid, _))) = c.next_stream(after) else {
                    break;
                };
                after = key.sequence;
                if !children.contains(&pid) {
                    continue;
                }
                let result = (|| {
                    c.control_stream(key, GAIN, 37)?;
                    c.control_stream(key, MUTE, 1)?;
                    let muted = c.mixer_info(key, 0)?[2] & 511;
                    let _ = sunlight_ipc::sleep_for_ns(32000000);
                    c.control_stream(key, MUTE, 0)?;
                    c.control_stream(key, GAIN, 100)?;
                    let restored = c.mixer_info(key, 0)?[2] & 511;
                    Ok::<_, AudioClientError>((muted, restored))
                })();
                println!("control pid={} muted/restored={:?}", pid, result);
            }
            for pid in children.into_iter().filter(|pid| *pid != 0) {
                let result = sunlight_libc::waitpid(pid);
                println!("child={} status={:?}", pid, result);
                failed |= !matches!(result, Ok(0));
            }
            if failed {
                return Err(AudioClientError::Transport);
            }
            return mixer_command(c, &["audioctl", "streams"]);
        }
        "exercise" => {
            let (rate, ch, pages, cycles) = (number(2)?, number(3)?, number(4)?, number(5)?);
            if !matches!(rate, 44100 | 48000)
                || !matches!(ch, 1 | 2)
                || !(1..=100000).contains(&pages)
                || !(1..=1000).contains(&cycles)
            {
                return Err(AudioClientError::BadRequest);
            }
            let mut buf = [0; 4096];
            let start = monotonic_millis();
            for cycle in 0..cycles {
                let key = c.open_s16(rate as u32, ch as u8)?;
                c.control_stream(key, VERIFY_TONE, 0)?;
                // Only on a fresh lease. Another producer may already be
                // rendering while we fill the first hardware periods.
                const PRIME_PAGES: u64 = 4;
                if pages >= PRIME_PAGES {
                    c.control_stream(key, FLUSH_PAUSED, 0)?;
                }
                if cycle == 0 {
                    println!(
                        "opened {} {} rate={} channels={}",
                        key.service, key.sequence, rate, ch
                    );
                }
                for page in 0..pages {
                    for (i, pair) in buf.chunks_exact_mut(2).enumerate() {
                        let frame = page * 1024 + i as u64 / ch;
                        let sample = if frame * 880 % rate < rate / 2 {
                            1500i16
                        } else {
                            -1500
                        };
                        pair.copy_from_slice(&sample.to_le_bytes());
                    }
                    let deadline = monotonic_millis() + 5000;
                    loop {
                        match c.submit_at(key, page * 1024, &buf[..2048 * ch as usize]) {
                            Ok(status) => {
                                if status.submitted_frames != (page + 1) * 1024 {
                                    return Err(AudioClientError::Transport);
                                }
                                if page + 1 == PRIME_PAGES {
                                    c.control_stream(key, RESUME, 0)?;
                                }
                                // Leave credit for jitter. Avoid hammering the service
                                // with full-queue retries during sustained workloads.
                                if status.buffered_frames >= 12288 {
                                    let _ = sunlight_ipc::sleep_for_ns(44000000);
                                }
                                if (page + 1) % 4096 == 0 {
                                    println!(
                                        "id={} submitted={} consumed={} underruns={} elapsed_ms={}",
                                        key.sequence,
                                        status.submitted_frames,
                                        status.consumed_frames,
                                        status.underruns,
                                        monotonic_millis() - start
                                    );
                                }
                                break;
                            }
                            Err(AudioClientError::Overflow) if monotonic_millis() < deadline => {
                                let _ = sunlight_ipc::sleep_for_ns(8000000);
                            }
                            Err(e) => return Err(e),
                        }
                    }
                }
                c.control_stream(key, DRAIN, 0)?;
                let deadline = monotonic_millis() + 5000;
                loop {
                    let s = c.stream_status()?;
                    if s.consumed_frames == pages * 1024 {
                        if cycle + 1 == cycles {
                            println!(
                                "cycles={} submitted={} consumed={} underruns={} elapsed_ms={}",
                                cycles,
                                s.submitted_frames,
                                s.consumed_frames,
                                s.underruns,
                                monotonic_millis() - start
                            );
                        }
                        break;
                    }
                    if monotonic_millis() > deadline {
                        return Err(AudioClientError::Timeout);
                    }
                    let _ = sunlight_ipc::sleep_for_ns(8000000);
                }
                c.release_pcm(key)?;
            }
            return Ok(());
        }
        _ => {}
    }
    let mut last = None;
    loop {
        let start = monotonic_millis();
        let revision = c.mixer_revision()?;
        let latency = monotonic_millis().saturating_sub(start);
        if last != Some(revision) {
            println!(
                "revision={} revision_ms={} render(count,total_ns,max_ns,late)={:?}",
                revision, latency,
                c.mixer_timing()?
            );
            println!(
                "recent(p50_ns,p95_ns),fixture(periods,mismatches)={:?}",
                c.mixer_diagnostics()?
            );
            let mut after = 0;
            for _ in 0..LIMIT {
                let Some((key, pid, app)) = c.next_stream(after)? else {
                    break;
                };
                after = key.sequence;
                let [rate, ch, flags, queued] = c.mixer_info(key, 0)?;
                let [_, submitted, consumed, counts] = c.mixer_info(key, 1)?;
                let image = c.mixer_info(key, 2)?;
                let mut name = [0; 24];
                for (b, w) in name.chunks_exact_mut(8).zip(image) {
                    b.copy_from_slice(&w.to_le_bytes());
                }
                let name = core::str::from_utf8(&name)
                    .unwrap_or("")
                    .trim_end_matches('\0');
                println!("{} {} pid={} app={} image={} rate={} ch={} gain={} mute={} state={} queue_bytes={} submitted={} consumed={} underruns={}",key.service,key.sequence,pid,app,name,rate,ch,flags&255,(flags>>8)&1,flags>>16,queued,submitted,consumed,counts>>32);
                if let Ok([last, low, empty, mixed]) = c.mixer_info(key, 4) {
                    println!("last_starved_ms={last} low_periods={low} empty_periods={empty} mixed_source_frames={mixed}");
                }
            }
            last = Some(revision);
        }
        if args[1] != "watch" {
            return Ok(());
        }
        let _ = sunlight_ipc::sleep_for_ns(250000000);
    }
}
