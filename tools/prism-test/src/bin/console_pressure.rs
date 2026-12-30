use prism_test::{
    conhost::{Event, Host},
    TerminalCore,
};
use std::{
    alloc::{GlobalAlloc, Layout, System},
    sync::atomic::{AtomicUsize, Ordering::Relaxed},
};

// Count fresh allocations separately from resizing existing Vec storage.
struct Counting;
#[global_allocator]
static ALLOC: Counting = Counting;
static FRESH: AtomicUsize = AtomicUsize::new(0);
// SAFETY: all pointers and layouts are forwarded unchanged to System.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        FRESH.fetch_add(1, Relaxed);
        System.alloc(l)
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        FRESH.fetch_add(1, Relaxed);
        System.alloc_zeroed(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        System.dealloc(p, l)
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        System.realloc(p, l, n)
    }
}

fn rss() -> usize {
    let smaps = std::fs::read_to_string("/proc/self/smaps_rollup").unwrap();
    smaps
        .lines()
        .find_map(|s| s.strip_prefix("Rss:"))
        .unwrap()
        .split_whitespace()
        .next()
        .unwrap()
        .parse::<usize>()
        .unwrap()
        * 1024
}
fn oldest(g: &TerminalCore) -> String {
    (0..80)
        .map(|x| g.viewport_cell(0, x, g.scrollback_len()).ch)
        .collect()
}

fn main() {
    const LINES: usize = 1000;
    const MAX_LINES: usize = 10_000;
    const LIMIT: usize = MAX_LINES * 80 * 4;
    let baseline = rss();
    let mut host = Host::new(80, 25, |_| {}).unwrap();
    assert!(!host.virtual_terminal_processing);
    let mut peak = baseline;
    for n in 0..LINES {
        host.write_console_w(&format!("{n:080}\r\n"));
        assert!(host.screen().scrollback_len() <= MAX_LINES);
        assert!(host.screen().scrollback_bytes() <= LIMIT);
        peak = peak.max(rss());
        assert!(peak - baseline <= LIMIT);
    }
    let g = host.screen();
    assert_eq!(g.history_lines(), 976);
    assert!(g.scrollback_len() > 0);
    let top = oldest(g);
    assert_eq!(top, format!("{:080}", 976 - g.scrollback_len()));
    println!(
        "history={} bytes={} rss_base={} rss_peak={} growth={}",
        g.scrollback_len(),
        g.scrollback_bytes(),
        baseline,
        peak,
        peak - baseline
    );

    // Reuse the same screen. The last cell has delayed wrap pending.
    host.set_console_cursor_position(0, 0).unwrap();
    let line: String = (0..400).map(|i| (b'a' + (i % 26) as u8) as char).collect();
    host.write_console_w(&line);
    let (x, y) = host.get_console_screen_buffer_info().cursor;
    assert_eq!((x, y), (79, 4));
    let g = host.screen();
    for (i, c) in line.chars().enumerate() {
        assert_eq!(g.cell(i / 80, i % 80).ch, c);
    }
    assert_eq!(
        (0..2000)
            .filter(|i| g.cell(i / 80, i % 80).ch.is_ascii_lowercase())
            .count(),
        400
    );
    assert_eq!(g.history_lines(), 976);

    let widths = [112, 178, 132, 160];
    for width in widths {
        let start = FRESH.load(Relaxed);
        host.enqueue(Event::Resize(width, 25)).unwrap();
        assert_eq!(FRESH.load(Relaxed) - start, 0, "fresh allocation on resize");
        assert_eq!(oldest(host.screen()), top);
        assert!(host.screen().scrollback_bytes() <= LIMIT);
        let w = usize::from(width);
        for frame in 0..8 {
            let cells: Vec<_> = (0..25 * w)
                .map(|i| {
                    let (r, c) = (i / w, i % w);
                    match (r == 0 || r == 24, c == 0 || c == w - 1) {
                        (true, true) => ('+', 15),
                        (true, false) => ('-', 15),
                        (false, true) => ('|', 15),
                        _ if (c + frame) % w < r * w / 25 => ('#', 10),
                        _ => (' ', 7),
                    }
                })
                .collect();
            host.write_console_output_w(0, 0, width, &cells).unwrap();
            let info = host.get_console_screen_buffer_info();
            assert_eq!(info.size, (width, 25));
            assert!(info.cursor.0 < width && info.cursor.1 < 25);
            for (i, (ch, _)) in cells.iter().enumerate() {
                assert_eq!(
                    host.screen().cell(i / w, i % w).ch,
                    *ch,
                    "width={w} frame={frame} index={i}"
                );
            }
            assert_eq!(oldest(host.screen()), top);
        }
        println!("width={w} frames=8 border cursor history OK fresh_allocations=0");
    }
    let result = format!(
        r#"{{
  "scroll": {{"lines": {LINES}, "columns": 80, "max_lines": {MAX_LINES}, "max_bytes": {LIMIT}, "max_rss_growth_bytes": {LIMIT}}},
  "wrap": {{"cells": {}, "rows": {}, "cursor": [{y}, {x}]}},
  "resize": {{"widths": {widths:?}, "border": true, "cursor_in_range": true, "oldest_preserved": true, "second_screen": false}}
}}
"#,
        line.len(),
        y + 1
    );
    assert_eq!(result, include_str!("../../golden/pressure.json"));
}
