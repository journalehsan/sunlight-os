use super::*;
use std::vec::Vec;

fn peer(pid: u64) -> Peer {
    Peer {
        pid,
        generation: pid + 1,
        app: pid + 2,
        image: [0; 3],
        controller: false,
        session: [1, 3],
    }
}
fn control(key: Lease, a: u64, v: u64) -> IpcMsg {
    IpcMsg::with_label(Msg::MIX_CONTROL)
        .word(0, key.service)
        .word(1, key.sequence)
        .word(2, a)
        .word(3, v)
}
fn run(f: impl FnOnce(&mut Engine)) {
    let mut queues: Vec<_> = (0..LIMIT).map(|_| PcmQueue::new()).collect();
    f(&mut Engine::new(queues.as_mut_slice().try_into().unwrap()));
}
fn sample(out: &[u8], index: usize) -> i16 {
    i16::from_le_bytes(out[2 * index..2 * index + 2].try_into().unwrap())
}
#[test]
fn independent_reference_saturation_controls_and_silence() {
    run(|e| {
        let mut out = [1; 4096];
        let mut reference = [0f64; 2048];
        for n in 0..=LIMIT {
            if n != 0 {
                let p = peer(n as u64);
                let key = e.create(p, 9, 48000, 2, true).unwrap();
                let gain = if n == 2 { 37 } else { 100 };
                e.request(p, &control(key, GAIN, gain)).unwrap();
                e.request(p, &control(key, MUTE, (n == 3) as u64)).unwrap();
                let mut bytes = Vec::new();
                for (i, r) in reference.iter_mut().enumerate() {
                    let v = match i % 5 {
                        0 => i16::MIN,
                        1 => i16::MAX,
                        _ => ((i * 73 + n * 4321) % 65536) as i16,
                    };
                    bytes.extend(v.to_le_bytes());
                    if n != 3 {
                        *r += v as f64 * gain as f64 / 100.0
                    }
                }
                e.submit(p, 9, Some(key), &bytes).unwrap();
            }
            for master in [100, 0, 49] {
                let plan = e.render(&mut out, master);
                assert_eq!(plan.bytes, if n == 0 { 0 } else { 4096 });
                for (i, r) in reference.iter().enumerate() {
                    let expected = (*r * master as f64 / 100.0).clamp(-32768., 32767.) as i32;
                    assert!((sample(&out, i) as i32 - expected).abs() <= 1);
                }
            }
        }
        let plan = e.render(&mut out, 0);
        e.commit(11, plan);
        e.observe_dma(11, 0, 11, 513);
        assert_eq!(e.status(peer(3)).consumed_frames, 513);
        e.observe_dma(11, 1, 0, 0);
        for n in 1..=LIMIT {
            assert_eq!(e.status(peer(n as u64)).consumed_frames, 1024)
        }
    });
}

#[test]
fn rational_clock_impulse_tone_and_split_blocks() {
    for channels in [1, 2] {
        run(|e| {
            let p = peer(1);
            let k = e.create(p, 7, 44100, channels, true).unwrap();
            let frames = 44100 * 20;
            let wave = |i: usize, ch: usize| {
                if i == 0 {
                    30000i16
                } else {
                    ((i as f64 * 440. * core::f64::consts::TAU / 44100.).sin() * 12000.) as i16
                        * (if ch == 1 { -1 } else { 1 })
                }
            };
            let mut emitted = 0;
            let mut out = [0; 4096];
            for start in (0..frames).step_by(733) {
                let end = (start + 733).min(frames);
                let bytes: Vec<_> = (start..end)
                    .flat_map(|i| {
                        (0..channels).flat_map(move |ch| wave(i, ch as usize).to_le_bytes())
                    })
                    .collect();
                e.submit(p, 7, Some(k), &bytes).unwrap();
                let plan = e.render(&mut out, 100);
                for i in 0..plan.bytes / 4 {
                    let x = (emitted + i) as f64 * 44100. / 48000.;
                    let index = x.floor() as usize;
                    for ch in 0..2 {
                        let lane = ch % channels as usize;
                        let a = wave(index.saturating_sub(1), lane) as f64;
                        let b = wave(index, lane) as f64;
                        let expected = (a + (b - a) * x.fract()) as i32;
                        assert!((sample(&out, 2 * i + ch) as i32 - expected).abs() <= 1);
                    }
                }
                emitted += plan.bytes / 4;
                e.commit(0, plan);
                e.observe_dma(0, 1, 1, 0);
                assert_eq!(e.status(p).consumed_frames, end as u64);
            }
            assert_eq!(emitted, 960000);
        });
    }
}
#[test]
fn simultaneous_rates_pause_drain_and_owner_death() {
    run(|e| {
        let a = peer(1);
        let b = peer(2);
        let key = e.create(a, 1, 44100, 1, true).unwrap();
        assert!(!e.expects_input());
        e.submit(a, 1, Some(key), &[1; 2048]).unwrap();
        assert!(e.expects_input());
        e.submit(b, 1, None, &[2; 4096]).unwrap();
        let mut out = [0; 4096];
        let plan = e.render(&mut out, 100);
        assert_eq!(sample(&out, 0), 771);
        e.commit(0, plan);
        e.observe_dma(0, 0, 0, 512);
        assert_eq!(e.status(a).consumed_frames, 470);
        assert_eq!(e.status(b).consumed_frames, 512);
        e.request(a, &control(key, PAUSE, 0)).unwrap();
        assert_eq!(e.render(&mut out, 100).bytes, 0);
        e.request(a, &control(key, RESUME, 0)).unwrap();
        e.request(a, &control(key, DRAIN, 0)).unwrap();
        assert!(e.expects_input(), "the second producer is still running");
        assert!(e.submit(a, 1, Some(key), &[0; 2]).is_err());
        let plan = e.render(&mut out, 100);
        assert_eq!(plan.bytes, 91 * 4);
        assert_eq!(sample(&out, 0), 257);
        e.commit(1, plan);
        assert_eq!(e.status(b).underruns, 1);
        e.reap(|pid, _| pid != b.pid);
        assert!(!e.expects_input(), "keep the silence guard during drain");
        e.submit(peer(3), 1, None, &[4; 4096]).unwrap();
        e.observe_dma(0, 2, 2, 0);
        assert_eq!(e.status(a).consumed_frames, 1024);
        assert_eq!(e.status(peer(3)).consumed_frames, 0);
        assert_eq!(e.tracks[0].as_ref().unwrap().state, State::Drained);
        assert_eq!(e.render(&mut out, 100).bytes, 4096);
        assert_eq!(sample(&out, 0), 1028);
    });
}
#[test]
fn authorization_stale_handles_and_legacy_stop() {
    run(|e| {
        let a = peer(1);
        let b = peer(2);
        let old = e.create(a, 1, 48000, 2, true).unwrap();
        assert!(e.release(b, Some(old)).is_err());
        assert!(e.release(a, None).is_err());
        e.release(a, Some(old)).unwrap();
        let key = e.create(a, 1, 48000, 2, true).unwrap();
        assert!(e.request(a, &control(old, GAIN, 0)).is_err());
        assert!(e.release(a, Some(old)).is_err());
        assert!(e.submit(a, 1, Some(old), &[0; 4]).is_err());
        let command = control(key, GAIN, 12);
        for caller in [
            b,
            Peer {
                generation: 99,
                ..a
            },
            Peer {
                controller: true,
                session: [1, 4],
                ..b
            },
        ] {
            assert!(e.request(caller, &command).is_err());
            assert_eq!(
                e.request(caller, &IpcMsg::with_label(Msg::MIX_NEXT).word(0, 0))
                    .unwrap()
                    .word_count,
                0
            );
        }
        let panel = Peer {
            controller: true,
            ..b
        };
        e.request(panel, &command).unwrap();
        assert!(e.request(panel, &control(key, FLUSH, 0)).is_err());
        e.submit(b, 1, None, &[1; 4]).unwrap();
        e.release(b, None).unwrap();
        assert!(e.occupied());
        assert_eq!(e.tracks[0].as_ref().unwrap().gain, 12);
    });
}
#[test]
fn aggregate_capacity_and_recovery() {
    run(|e| {
        let p = peer(1);
        assert!(e.create(p, 1, 96000, 1, true).is_err());
        assert!(e.create(p, 1, 48000, 4, true).is_err());
        for len in [0, 3, 4097] {
            assert!(e.submit(p, 1, None, &[0; 4097][..len]).is_err());
        }
        assert!(!e.occupied());
        for n in 1..=LIMIT {
            let owner = peer(n as u64);
            for _ in 0..16 {
                e.submit(owner, 1, None, &[1; 4096]).unwrap();
            }
            assert!(e.submit(owner, 1, None, &[1; 4]).is_err());
        }
        assert!(e.create(peer(20), 1, 48000, 1, true).is_err());
        assert_eq!(e.queued(), LIMIT * 16384);
        e.reap(|_, _| false);
        for _ in 0..100 {
            let k = e.create(p, 1, 48000, 2, true).unwrap();
            e.submit(p, 1, Some(k), &[0; 4096]).unwrap();
            e.request(p, &control(k, DRAIN, 0)).unwrap();
            let plan = e.render(&mut [0; 4096], 65);
            e.commit(0, plan);
            e.observe_dma(0, 1, 1, 0);
            assert_eq!(e.release(p, Some(k)).unwrap().buffered_frames, 0);
        }
        assert!(!e.occupied());
        std::println!(
            "engine={} arena={} track={} plan={}",
            core::mem::size_of::<Engine>(),
            core::mem::size_of::<[PcmQueue; LIMIT]>(),
            core::mem::size_of::<Track>(),
            core::mem::size_of::<Plan>()
        );
    });
}

#[test]
fn fenced_submit_rejects_replay_and_skips() {
    run(|e| {
        let p = peer(1);
        let key = e.create(p, 9, 44100, 1, true).unwrap();
        assert!(e.check_offset(p, key, 0).is_ok());
        assert!(e.check_offset(peer(2), key, 0).is_err());
        e.submit(p, 9, Some(key), &[0; 18]).unwrap();
        assert!(e.check_offset(p, key, 0).is_err());
        assert!(e.check_offset(p, key, 10).is_err());
        assert!(e.check_offset(p, key, 9).is_ok());
        assert_eq!(e.status(p).submitted_frames, 9);
        e.release(p, Some(key)).unwrap();
        e.create(p, 9, 44100, 1, true).unwrap();
        assert!(e.check_offset(p, key, 0).is_err());
    });
}

#[test]
fn paused_seek_keeps_identity_controls_and_restarts_offset() {
    run(|e| {
        let owner = peer(1);
        let panel = Peer {
            controller: true,
            ..peer(2)
        };
        let key = e.create(owner, 42, 48000, 2, true).unwrap();
        e.submit(owner, 42, Some(key), &[1; 4096]).unwrap();
        e.request(panel, &control(key, GAIN, 41)).unwrap();
        e.request(panel, &control(key, MUTE, 1)).unwrap();
        e.request(owner, &control(key, PAUSE, 0)).unwrap();
        assert!(e.request(panel, &control(key, FLUSH_PAUSED, 0)).is_err());
        e.request(owner, &control(key, FLUSH_PAUSED, 0)).unwrap();
        assert!(e.check_offset(owner, key, 1024).is_err());
        e.check_offset(owner, key, 0).unwrap();
        let info = IpcMsg::with_label(Msg::MIX_INFO)
            .word(0, key.service)
            .word(1, key.sequence)
            .word(2, 0);
        let state = e.request(panel, &info).unwrap();
        assert_eq!(
            state.words[2],
            41 | (1 << 8) | ((State::Paused as u64) << 16)
        );
        assert_eq!(state.words[3], 0);
        e.request(owner, &control(key, RESUME, 0)).unwrap();
        e.submit(owner, 42, Some(key), &[1; 4096]).unwrap();
        let status = e.release(owner, Some(key)).unwrap();
        assert_eq!(status.submitted_frames, 1024);
        assert!(e.request(panel, &info).is_err());
    });
}

#[test]
fn draining_tail_is_silent_while_running_shortfall_is_counted_once() {
    run(|e| {
        let p = peer(1);
        let other = peer(2);
        let key = e.create(p, 1, 48000, 2, true).unwrap();
        let mut out = [0; 4096];
        for i in 0..4 {
            if i == 0 || i == 2 {
                e.submit(p, 1, Some(key), &[1; 32]).unwrap();
            }
            if i == 2 {
                e.request(p, &control(key, DRAIN, 0)).unwrap();
            }
            e.submit(other, 1, None, &[2; 4096]).unwrap();
            let plan = e.render(&mut out, 100);
            e.commit_at(i, plan, 100 + i as u64 * 20);
            assert_eq!(e.status(p).underruns, 1);
            e.observe_dma(i, 1, i + 1, 0);
        }
        let info = IpcMsg::with_label(Msg::MIX_INFO)
            .word(0, key.service)
            .word(1, key.sequence)
            .word(2, 4);
        assert_eq!(&e.request(p, &info).unwrap().words[..4], &[100, 2, 1, 16]);
        assert_eq!(e.status(p).consumed_frames, 16);
        assert_eq!(e.status(other).underruns, 0);
    });
}

#[test]
fn fresh_producer_can_prime_during_other_playback() {
    run(|e| {
        let p = peer(1);
        let other = peer(2);
        let key = e.create(p, 1, 48000, 2, true).unwrap();
        e.request(p, &control(key, FLUSH_PAUSED, 0)).unwrap();
        let mut out = [0; 4096];
        for i in 0..4 {
            e.submit(p, 1, Some(key), &[1; 4096]).unwrap();
            e.submit(other, 1, None, &[2; 4096]).unwrap();
            let plan = e.render(&mut out, 100);
            e.commit_at(i, plan, 100 + i as u64 * 20);
            e.observe_dma(i, 1, i + 1, 0);
            assert_eq!(e.status(p).consumed_frames, 0);
            assert_eq!(e.status(other).consumed_frames, (i as u64 + 1) * 1024);
        }
        e.request(p, &control(key, RESUME, 0)).unwrap();
        let plan = e.render(&mut out, 100);
        e.commit_at(4 % PERIODS, plan, 180);
        e.observe_dma(4 % PERIODS, 1, 5 % PERIODS, 0);
        assert_eq!(e.status(p).consumed_frames, 1024);
        assert_eq!(e.status(p).underruns, 0);
    });
}
