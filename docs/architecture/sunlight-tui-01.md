# SUNLIGHT-TUI-01 — shared native terminal presentation

Legacy Top stays in the image. The opt-in candidate and the synthetic
demo run from disposable media. See the [measurement ledger](sunlight-tui-01-results.json)
and [evidence index](../../target/tui-01/README.md).

## Ownership and profiles

The workspace already had a crate named sunlight-tui. Its default
`framebuffer` feature keeps the boot, login and TTY API and build-time
fontdue assets for kernel, sunlight-tty and tty_server. Terminal consumers
disable defaults. Cargo features are additive: measure profiles in separate
builds, since a workspace build can also enable framebuffer or Ratatui.

```toml
sunlight-tui = { path = "../sunlight-tui", default-features = false, features = ["native"] }
```

- No features: no_std formatters, fixed Text, semantic theme, cell fields,
  layout, glyphs and a buffered byte sink. Unicode segmentation and width
  use the workspace's existing no_std dependencies. No allocator, font
  rasterization, Ratatui, service discovery or event loop required.
- native: libc descriptor checks, environment, winsize and writer. Initialize
  `sunlight_libc::env::init(envp)` from the entry register before detection.
  demo adds IPC for serial receipts and exit. No utility was migrated.
- ratatui: optional ratatui-core with defaults off, input decoder,
  two-buffer Terminal diffs, bounded PTY backend and Screen widgets.
  With native, Session owns alternate screen, wrap and cursor restoration.
  The application supplies allocation, input polling, deadlines and panic
  cleanup. Backend caps the grid at 200×70; changed runs share cursor
  positioning and colors, with 16 KiB staging and writes up to 4096 bytes.
- Top still owns clock lookup, 1 Hz deadlines, ESC expiry, navigation,
  process identity, sort/filter/tree, memory policy, viewport flags and
  telemetry. Its adaptive heap remains capped at 8 MiB. The shared
  telemetry Monitor and MemoryView still own sampling and accounting.
  Screen owns headings, selection, table rows, alignment, meters, segments
  and shortcuts; Top supplies columns, labels and values.
- SunShell still sets up pipes, redirection and the IDLE-04C event-driven
  foreground relay. Native libc isatty asks SYS_TERMINAL about the actual
  fd; geometry alone does not prove that stdout is a terminal. Sunlight
  Terminal publishes geometry and displays the PTY stream. Existing
  sunlight-utils byte streams and sunlight-fetch progress remain independent.
  No scheduler, timer, PTY, renderer or production default changes.

## Output contract and examples

Parse `ColorMode::parse` on the complete flag. Auto disables styling on a
non-terminal or nonempty NO_COLOR. Never is plain; explicit always overrides
both and requests SGR, never cursor movement. Detect fd 2 separately.
TERM=dumb gives plain in auto; graphical pixels or COLORTERM truecolor/24bit
select RGB, then TERM ending in 256color, otherwise ANSI16. These are hints,
not negotiation. Mono is caller-selected emphasis without chroma. Styles
reset after each value; use separate spans, not nested SGR. The caller
chooses decoration using terminal status and must escape control characters
in untrusted display names. Plain preserves caller data. Flush explicitly.

```rust
use core::fmt::Write;
use sunlight_tui::{formatting::{Bytes, Meter, Percent}, output::{writer, Output, ColorMode},
                   theme::Role, glyphs::Glyph, width::{Align, Field}};
let profile = Output::detect(1, ColorMode::Auto);
let mut out = writer::<1024>(1);
let name = Field("docs/", 16, Align::Left, "...");
writeln!(out, "{} {}", profile.style(Role::Directory, name), Bytes(Some(4096)))?;
if profile.terminal && profile.columns >= 32 {
    write!(out, "[{}] ", Meter(7250, 16, false))?;
}
writeln!(out, "{}", Percent(Some(7250)))?;
writeln!(out, "free {}", Bytes(Some(512 << 20)))?;
if profile.terminal {
    write!(out, "{} {} ", profile.style(Role::Accent, "root"), Glyph::Separator.get(false))?;
}
out.flush()?;
```

Interactive example (enable native and ratatui):

```rust
use sunlight_tui::{backend::{Io, Pty}, ratatui::terminal::Terminal,
                   session::{Session, Native}, widgets::{Screen, PALETTES}};
fn show() -> Result<(), Io> {
    let _session = Session::enter()?;
    let mut term = Terminal::new(Pty::new(Native(None)))?;
    term.draw(|frame| {
        let mut screen = Screen { buffer: frame.buffer_mut(), colors: PALETTES[0], unicode: false };
        screen.heading(0, 0, 20, "Storage");
        screen.meter(0, 1, 20, Some(7250));
    })?;
    Ok(())
}
```

Keep the guard across the event loop. Return through Drop before process
exit; call `session::leave()` explicitly on aborting panic. The guard refuses
redirected stdout. Use the candidate's native_poll loop for input and
resize integration. No background thread or new wakeup is installed.

Field clips on extended grapheme boundaries and measures display cells
before styling. Text is a byte-bounded UTF-8 buffer; a rejected write
does not split a scalar. Width estimates do not establish native glyph
support. Screen retains Top's single-cell path: use printable ASCII and
tested blocks/rules. The backend substitutes '?' for symbols over four
bytes. Neither combining composition nor two-cell rendering is qualified
in the native grid. TOP-03's clipped sun remains '*'. No icon font assumed.

## Qualification

91 hosted tests passed: 16 telemetry, 4 Top, 48 TTY, 14 existing
framebuffer and 9 terminal tests. The eight basic cases also passed
without default features. The unchanged-frame test draws twice into a
short-write-capable wire and checks zero additional output.

KVM2, 2 GiB, IDLE-04C final release, automatic clocks, software Display,
1280×800, identical snapshot inputs per pair, independent guests on
0,2 (prompt) and 4,6 (live). Both pairs admitted one-shot. Percentages
use the TOP-03 stable endpoints and summed core elapsed time. The final
pair was shorter than TOP-03; other host work and simultaneous guests
varied. These observations pass the +2 point ceiling; the +0.062 point
difference from TOP-03 is not a statistical equivalence result.

| Build | Window | Prompt | Live | Difference | Top task |
|---|---:|---:|---:|---:|---:|
| TOP-03 | 300 s | 8.163% | 8.313% | +0.1504 pp | 0.020% |
| Extraction before table refinement | 300 s | 16.569% | 16.940% | +0.3713 pp | 0.11674% |
| Final | 120 s | 7.050% | 7.262% | +0.2125 pp | 0.019% |

At 97×24 the first draw used three allocations, 202,792 bytes peak;
private residency stayed 2,469,888 bytes. Final renderer totals including
startup: 222,780 bytes, 132 writes, 126 ticks, 81 fresh samples, zero
timed allocations (1,768 bytes and 1.05 writes/turn vs 1,706 and 1.01).
These count backend traffic, excluding session enter/leave, not PTY
requests or repaints. A separate periodic-clock pause added zero draws,
bytes, writes or allocations over 38 ticks. At 40×12 four native draws
produced three empty diffs and one write total.

The large display run used TOP-03's 2048×1440 image. Maximize changed
97×24 to 200×64 with one clear and 1,133,728 bytes peak, matching TOP-03.
QMP captured navigation, memory, tree, filtering, sort, palette and ASCII
modes, and six viewport caps. Seven normal quits reaped and restored the
prompt; the eighth launch ended via Alt+F4 with Terminal and child reaped,
PTY destroyed and desktop visible. See [Top](../../target/tui-01/matrix3/80x24.png),
[restored](../../target/tui-01/matrix3/restored.png) and
[closed](../../target/tui-01/matrix3/closed.png). These are scanouts,
not physical keyboard tests.

Native stripped release size probes: static output 12,712 bytes, native
style + units + buffering 16,880 (+4,168), adding a Ratatui draw and
session 70,128 (+53,248). Deltas include the exercised code, not a fixed
library tax. Demo 29,168; candidate 132,208 vs 131,488 (+720). The demo
used zero allocations and one write: 414 bytes RGB, 263 with a 24-column
cap, 209 with color never, 168 redirected. Both the pipe reader and the
reopened /tmp/tui matched [plain.txt](../../target/tui-01/plain.txt) to EOF.
See [demo](../../target/tui-01/final-cli/color.png) and
[narrow](../../target/tui-01/final-cli/narrow.png). A separate native
200,000-row Bytes/Percent/Duration loop took 40 ms (5 million rows/s,
zero allocations); earlier 150 and 30 ms runs show host and clock
variability. This excludes I/O. NO_COLOR and forced color precedence
were tested as hosted policy inputs, not shell environment propagation.

## Decisions

- TERMINAL-FONT-01: ready to investigate clipping, glyph coverage and cell advances.
- SUNLIGHT-UTILS-UX-01: ready for optional styling with byte fixtures.
- SUNLIGHT-UTILS-UX-02: conditional on per-utility output compatibility and font coverage.
- SUNSHELL-UX-01: ready for an isolated prompt prototype; track visible cells separately from SGR and verify editing and wrapping.
- Production Top: hold. Keep legacy default pending same-publication Tasks parity, broader core/input coverage and repeated performance measurements.
