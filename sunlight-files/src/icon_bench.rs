use super::*;
use core::hint::black_box;
use sunlight_icons::{Provider, Symbol};
use sunlight_ipc::monotonic_now_ns;

fn now() -> u64 {
    monotonic_now_ns().unwrap()
}
fn measure(name: &str, size: u32, count: u64, overhead: u64, mut operation: impl FnMut()) -> u64 {
    let mut samples = [0u64; 21];
    let before = libc::alloc::heap_stats();
    let start = now();
    operation();
    let first = now().saturating_sub(start + overhead);
    for sample in &mut samples {
        let start = now();
        for _ in 0..count {
            operation();
        }
        *sample = now().saturating_sub(start + overhead) / count;
    }
    let after = libc::alloc::heap_stats();
    samples.sort_unstable();
    debug_log(&format!(
        "[ICON03] {name} size={size} first={first} median={} p95={} allocations={} peak={}\n",
        samples[10],
        samples[19],
        after.allocation_count - before.allocation_count,
        after.high_water_allocated_bytes
    ));
    samples[10]
}
pub(super) fn run(app: &FilesApp, canvas: &mut Canvas, theme: &Theme) {
    if monotonic_now_ns().is_err() {
        debug_log("[ICON03] no clock\n");
        return;
    }
    debug_log(&format!(
        "[ICON03] resolution={:?}\n",
        sunlight_ipc::monotonic_resolution_ns()
    ));
    let overhead = measure("clock", 0, 1, 0, || {
        black_box(());
    });
    let mut pixels = [0u32; 24 * 24];
    let mut tile = Canvas::new(&mut pixels, 24, 24, 24);
    for (symbol, size) in [
        (Symbol::Next, 16),
        (Symbol::Home, 18),
        (Symbol::Grid, 20),
        (Symbol::SaveAs, 24),
    ] {
        let name = symbol.entry().id;
        measure("lookup", size, 524288, overhead, || {
            black_box(Symbol::lookup(black_box(name)).unwrap());
        });
        measure("mask", size, 8388608, overhead, || {
            black_box(black_box(symbol).mask(Provider::Tabler, size).unwrap());
        });
        measure("draw", size, 32768, overhead, || {
            assert!(black_box(symbol).draw(
                &mut tile,
                Provider::Tabler,
                Rect::new(0, 0, size, size),
                theme.text
            ));
            black_box(&tile.pixels);
        });
    }
    measure("toolbar", 0, 128, overhead, || {
        app.draw_toolbar(canvas, theme, app.layout.toolbar)
    });
    measure("sidebar", 0, 128, overhead, || {
        app.draw_sidebar(canvas, theme, app.layout.sidebar)
    });
}
