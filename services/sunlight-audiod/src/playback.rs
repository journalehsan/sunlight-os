use super::*;
use sunlight_audiod::lease::Lease;
use sunlight_ipc::AudiodMsg as M;

pub(super) fn playback(state: &mut ServiceState, msg: &IpcMsg) -> Result<IpcMsg, u64> {
    let p = Peer::caller(msg.badge).ok_or(M::ERR_BAD_REQUEST)?;
    let w = msg.words;
    let reply = IpcMsg::with_label(M::REPLY);
    match (msg.label, msg.word_count, msg.cap_count) {
        (M::MIX_REVISION, 1, 0) if w[0] == 1 && p.controller => Ok(reply
            .word(0, state.mixer.revision)
            .word(1, sunlight_ipc::current_process_generation())
            .word(2, p.session[0])
            .word(3, p.session[1])),
        (M::GET_STREAM_STATUS, 0, 0) => Ok(pack_audio_stream_status(state.mixer.status(p))),
        (M::STOP, 0, 0) => Ok(pack_audio_stream_status(state.mixer.release(p, None)?)),
        (M::STOP, 2, 0) => Ok(pack_audio_stream_status(state.mixer.release(
            p,
            Some(Lease {
                service: w[0],
                sequence: w[1],
            }),
        )?)),
        (M::RELEASE_PCM, 2, 0) => {
            state.mixer.release(
                p,
                Some(Lease {
                    service: w[0],
                    sequence: w[1],
                }),
            )?;
            Ok(reply)
        }
        (M::ACQUIRE_PCM, 0, 0) | (M::OPEN_PCM, 3, 0) => {
            if state.tone_frames_left != 0 {
                return Err(M::ERR_OVERFLOW);
            }
            state.reprobe_output(true);
            if state.device.is_none() {
                return Err(M::ERR_UNAVAILABLE);
            }
            let (rate, ch) = if msg.label == M::ACQUIRE_PCM {
                (48000, 2)
            } else {
                if w[2] != 16 {
                    return Err(M::ERR_INVALID_FORMAT);
                }
                (w[0], w[1])
            };
            let key = state.mixer.create(
                p,
                sunlight_ipc::current_process_generation(),
                rate,
                ch,
                true,
            )?;
            Ok(reply.word(0, key.service).word(1, key.sequence))
        }
        (M::SUBMIT_PCM, 1 | 3 | 4, 1) => {
            if w[0] == 0 || w[0] > 4096 {
                return Err(M::ERR_OVERFLOW);
            }
            if state.tone_frames_left != 0 || state.device.is_none() {
                return Err(M::ERR_UNAVAILABLE);
            }
            let key = (msg.word_count >= 3).then_some(Lease {
                service: w[1],
                sequence: w[2],
            });
            if msg.word_count == 4 {
                state
                    .mixer
                    .check_offset(p, key.ok_or(M::ERR_BAD_REQUEST)?, w[3])?;
            }
            if !state.ensure_output() {
                return Err(M::ERR_DEVICE_FAILED);
            }
            let ptr = shm_map(msg.caps[0]).map_err(|_| M::ERR_BAD_REQUEST)?;
            let bytes = unsafe { core::slice::from_raw_parts(ptr, w[0] as usize) };
            let result =
                state
                    .mixer
                    .submit(p, sunlight_ipc::current_process_generation(), key, bytes);
            let _ = shm_free(msg.caps[0]);
            result.map(pack_audio_stream_status)
        }
        _ => state.mixer.request(p, msg),
    }
}
