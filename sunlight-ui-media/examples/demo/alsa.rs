//! Demo-only Linux implementation of the Sunlight Media sink boundary.
//! ALSA owns pacing. No device handle leaves the decoder thread.
use std::ffi::{c_char, c_void};
use sunlight_media::{output::AudioSink, MediaError, MediaErrorKind};
type Handle = *mut c_void;
#[link(name = "asound")]
extern "C" {
    fn snd_pcm_open(p: *mut Handle, name: *const c_char, stream: i32, mode: i32) -> i32;
    fn snd_pcm_set_params(
        p: Handle,
        format: i32,
        access: i32,
        channels: u32,
        rate: u32,
        resample: i32,
        latency: u32,
    ) -> i32;
    fn snd_pcm_writei(p: Handle, data: *const c_void, frames: usize) -> isize;
    fn snd_pcm_delay(p: Handle, delay: *mut isize) -> i32;
    fn snd_pcm_drop(p: Handle) -> i32;
    fn snd_pcm_prepare(p: Handle) -> i32;
    fn snd_pcm_drain(p: Handle) -> i32;
    fn snd_pcm_close(p: Handle) -> i32;
}
pub struct Output {
    handle: Handle,
    submitted: u64,
    volume: u8,
}
const ERROR: MediaError = MediaError::new(MediaErrorKind::AudioOutput, 0);
impl Output {
    pub fn open(null: bool) -> Result<Self, MediaError> {
        let mut h = std::ptr::null_mut();
        // SAFETY: ALSA initializes one owned playback handle. The constants
        // select S16_LE and RW_INTERLEAVED, with 60 ms target latency.
        unsafe {
            if snd_pcm_open(
                &mut h,
                (if null { c"null" } else { c"default" }).as_ptr(),
                0,
                0,
            ) < 0
            {
                return Err(ERROR);
            }
            let out = Self {
                handle: h,
                submitted: 0,
                volume: 100,
            };
            if snd_pcm_set_params(h, 2, 3, 2, 48000, 1, 60000) < 0 {
                return Err(ERROR);
            }
            Ok(out)
        }
    }
}
// SAFETY: every call holds exclusive access to a configured, live PCM.
impl AudioSink for Output {
    fn write(&mut self, bytes: &[u8]) -> Result<u64, MediaError> {
        let mut samples = [0i16; 2048];
        if bytes.len() > 4096 || !bytes.len().is_multiple_of(4) {
            return Err(ERROR);
        }
        for (sample, pair) in samples.iter_mut().zip(bytes.chunks_exact(2)) {
            *sample =
                (i16::from_le_bytes([pair[0], pair[1]]) as i32 * self.volume as i32 / 100) as i16;
        }
        let frames = bytes.len() / 4;
        let mut sent = 0;
        while sent < frames {
            let n = unsafe {
                snd_pcm_writei(
                    self.handle,
                    samples[sent * 2..].as_ptr().cast(),
                    frames - sent,
                )
            };
            if n <= 0 {
                return Err(ERROR);
            }
            sent += n as usize;
        }
        self.submitted += sent as u64;
        self.position_frames()
    }
    fn position_frames(&mut self) -> Result<u64, MediaError> {
        let mut delay = 0;
        if unsafe { snd_pcm_delay(self.handle, &mut delay) } < 0 {
            return Err(ERROR);
        }
        Ok(self.submitted.saturating_sub(delay.max(0) as u64))
    }
    fn drain(&mut self) -> Result<u64, MediaError> {
        if unsafe { snd_pcm_drain(self.handle) } < 0 {
            return Err(ERROR);
        }
        Ok(self.submitted)
    }
    fn flush(&mut self) -> Result<(), MediaError> {
        unsafe {
            if snd_pcm_drop(self.handle) < 0 || snd_pcm_prepare(self.handle) < 0 {
                return Err(ERROR);
            }
        }
        Ok(())
    }
    fn set_position_frames(&mut self, f: u64) {
        self.submitted = f
    }
    fn set_volume(&mut self, v: u8) {
        self.volume = v.min(100)
    }
}
impl Drop for Output {
    fn drop(&mut self) {
        unsafe {
            snd_pcm_close(self.handle);
        }
    }
}
