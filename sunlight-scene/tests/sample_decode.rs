use sunlight_media::{
    avi::AviDemuxer,
    generation::PlaybackGenerations,
    source::{BufferedSource, MemorySource},
    video::VideoFramePool,
};

const SAMPLE: &[u8] = include_bytes!("../../assets/video/sunlight-scene-sample.avi");

#[test]
fn bundled_sample_decodes_all_frames() {
    let mut generations = PlaybackGenerations::new();
    let generation = generations.begin();
    let source = BufferedSource::new(MemorySource::new(SAMPLE)).expect("buffered source");
    let mut avi = AviDemuxer::buffered(source, &generation).expect("AVI parser");
    let metadata = avi.metadata();
    assert_eq!(metadata.container, *b"AVI ");
    assert_eq!(metadata.codec, *b"MJPG");
    assert_eq!((metadata.width, metadata.height), (320, 180));
    assert_eq!(metadata.frame_rate(), (24, 1));
    assert!(!metadata.audio);

    let pool = VideoFramePool::default();
    let mut frames = 0;
    let mut checksum = 0u64;
    while let Some(packet) = avi.next_packet().expect("packet") {
        let frame = pool
            .decode_mjpeg(&packet)
            .expect("MJPEG decode")
            .publish(&mut generations, |frame| frame)
            .expect("current generation");
        checksum =
            checksum.wrapping_add(frame.pixels().iter().map(|&byte| byte as u64).sum::<u64>());
        frames += 1;
    }
    assert_eq!(frames, 120);
    assert_ne!(checksum, 0);
}
