//! Run in a separate process so this is the only owner of the image counter.
use std::hint::black_box;
use std::time::Instant;
use sunlight_ipc::vfs_rpc::storage_trace::{completed, enabled, position, LIMIT};

#[test]
fn image_prefix_and_saturated_cost() {
    let tracing = option_env!("SUNLIGHT_STORAGE_TRACE") == Some("1")
        && option_env!("SUNLIGHT_MINIX_RW") == Some("1");
    assert_eq!(enabled(), tracing);
    assert_eq!(position(), 0);
    for index in 1..=LIMIT {
        assert_eq!(completed(), tracing.then_some(index));
        assert_eq!(position(), if tracing { index } else { 0 });
    }
    // Report only. Host scheduling noise must never control admission.
    let start = Instant::now();
    for _ in 0..1_000_000 {
        black_box(position());
        black_box(completed());
        black_box(position());
    }
    let elapsed = start.elapsed();
    assert_eq!(completed(), None);
    assert_eq!(position(), if tracing { LIMIT } else { 0 });
    eprintln!("trace={tracing} saturated_iterations=1000000 elapsed={elapsed:?}");
}
