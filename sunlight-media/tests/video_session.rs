#[path = "common/avi.rs"]
mod fixture;

use fixture::{chunk, file, JPEG};
use sunlight_media::{
    avi::AviError,
    source::{MemorySource, SourceError},
    video_clock::State,
    video_session::{FrameCounts, SessionError, VideoSession},
};

fn open(bytes: &[u8]) -> Result<VideoSession<MemorySource<'_>>, SessionError> {
    VideoSession::open(|_| Ok(MemorySource::new(bytes)), || 0)
}

#[test]
fn pause_rebases_pending_frame_and_close_invalidates_both_slots() {
    let bytes = file(&chunk(b"00dc", JPEG).repeat(3));
    let mut session = open(&bytes).unwrap();
    assert_eq!(session.frame().pts().unwrap().ticks, 9);
    assert_eq!(session.position_ms(), 0);
    assert!(!session.advance(|| 1).unwrap());
    session.pause(10_000_000).unwrap();
    let counts = session.counts();
    assert_eq!(counts.decoded, 2);
    assert_eq!(session.deadline_ns().unwrap(), None);
    assert!(!session.advance(|| panic!("paused")).unwrap());
    assert_eq!(counts, session.counts());
    session.resume(5_010_000_000).unwrap();
    assert_eq!(session.deadline_ns().unwrap(), Some(5_041_666_667));
    assert!(!session.advance(|| 5_041_666_666).unwrap());
    assert!(session.advance(|| 5_041_666_667).unwrap());
    assert_eq!(session.position_ms(), 42);
    assert!(!session.advance(|| 5_042_000_000).unwrap());
    let token = session.frame().generation().clone();
    drop(session);
    assert!(token.is_cancelled());
}

#[test]
fn expired_frames_never_hide_final_picture_or_extend_observed_duration() {
    let bytes = file(&chunk(b"00dc", JPEG).repeat(3));
    let mut session = open(&bytes).unwrap();
    assert!(!session.advance(|| 200_000_000).unwrap());
    assert!(session.advance(|| 200_000_000).unwrap());
    assert_eq!(session.frame().pts().unwrap().ticks, 11);
    assert_eq!(
        session.counts(),
        FrameCounts {
            decoded: 3,
            published: 2,
            dropped: 1
        }
    );
    assert!(session.advance(|| 200_000_000).unwrap());
    assert_eq!(session.state(), State::Ended);
    assert_eq!(session.duration_ms(), 125);
    assert_eq!(session.deadline_ns().unwrap(), None);
}

#[test]
fn bad_sources_and_late_decode_errors_are_recoverable() {
    assert!(matches!(
        VideoSession::<MemorySource>::open(|_| Err(SourceError::Allocation), || 0),
        Err(SessionError::Container(AviError::Source(
            SourceError::Allocation
        )))
    ));
    assert!(open(b"RIFF....WAVE").is_err());
    let mut bytes = file(&chunk(b"00dc", JPEG));
    assert!(open(&bytes[..bytes.len() - 1]).is_err());
    let offset = bytes.windows(4).position(|w| w == b"MJPG").unwrap();
    bytes[offset..offset + 4].copy_from_slice(b"H264");
    assert!(open(&bytes).is_err());
    let bytes = file(&[chunk(b"00dc", JPEG), chunk(b"00dc", b"bad")].concat());
    let mut session = open(&bytes).unwrap();
    let token = session.frame().generation().clone();
    assert!(matches!(
        session.advance(|| 1),
        Err(SessionError::Decode(_))
    ));
    assert_eq!(session.counts().published, 1);
    drop(session);
    assert!(token.is_cancelled());
    assert!(open(&file(&chunk(b"00dc", JPEG))).is_ok());
}
