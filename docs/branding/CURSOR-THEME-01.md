# CURSOR-THEME-01 — Breeze-based SunlightOS cursor theme

## Status

Implemented in the shared `sunlight-display` cursor path. Ordinary cursor
silhouettes come from KDE Breeze; SunlightOS adds an orange/amber Horizon badge
only to determinate progress and busy cursors.

## Upstream foundation

- Repository: `https://invent.kde.org/plasma/breeze.git`
- Release: `v6.8.4`
- Resolved commit: `82a80257d6b756844bcd103827ba253652d172c5`
- Selected unmodified source files: `assets/cursors/breeze-upstream/v6.8.4/source/`
- Attribution and license files: `COPYING`, `COPYING-ICONS`, and `AUTHORS` in
  `assets/cursors/breeze-upstream/v6.8.4/`

The cursor source is distributed with KDE Breeze's GNU GPL v2 notice. The
related Breeze artwork notice is retained as `COPYING-ICONS`; no attribution or
license text was removed.

The selected source files preserve the Breeze pointer, hand/link, text,
resize, move, help, not-allowed, and crosshair geometry. Final assets are
rendered from `docs/images/cursors/*.svg` by `tools/gen_cursors.sh` into the
existing shared `assets/cursors/*.tga` location.

## Asset inventory

| Cursor role | SunlightOS source | Hotspot | Notes |
| --- | --- | ---: | --- |
| Default pointer | `pointer.svg` | `(4,4)` | Breeze `default.svg` |
| Link pointer | `hand.svg` | `(16,4)` | Breeze `pointer.svg` |
| Text selection | `text.svg` | `(16,15)` | Breeze I-beam |
| Horizontal/vertical resize | `resize-h.svg`, `resize-v.svg` | `(16,15)` | Breeze arrows |
| Diagonal resize | `resize-nwse.svg`, `resize-nesw.svg` | `(16,15)` | Breeze diagonal arrows |
| Move | `move.svg` | `(15,15)` | Breeze `fleur.svg` |
| Help/context | `question.svg` | `(4,4)` | Breeze `help.svg` |
| Not allowed | `not-allowed.svg` | `(16,15)` | Breeze prohibition symbol |
| Precision | `crosshair.svg` | `(17,17)` | Breeze crosshair |
| Progress | `progress.svg` | `(4,4)` | Breeze pointer plus static Horizon sun |
| Busy | `wait.svg`, `wait-02.svg` … `wait-08.svg` | `(4,4)` | Eight rotating Horizon frames; `wait.svg` is the static frame |

All sprites remain 32×32, top-down 32-bit BGRA TGA files. The existing
compositor and hardware cursor upload path are reused; no new runtime loader or
application-specific cursor assets were added.

## Sunlight-specific design

The ordinary family stays neutral black/white for contrast on both light and
dark surfaces. The busy/progress badge uses the exact Horizon artwork stops:

- Warm amber: `#FFDE6B`
- Sunlight orange: `#FFAC27`
- Horizon deep orange: `#FF712B` (reserved for the source artwork; not needed
  in the small cursor badge)
- White outline: `#FFFFFF`

Busy and progress retain the Breeze pointer silhouette and add a small,
symmetrical eight-ray sun badge. Busy advances one highlighted ray every
120 ms; the center remains fixed and the hotspot stays at `(4,4)`. The static
`wait.svg` frame is suitable for reduced-motion presentation, but the current
SunlightOS compositor has no runtime reduced-motion preference or Light/Dark
cursor selector. Because the family is high-contrast and neutral outside the
badge, it is shared across both themes without an additional theme system.

## Integration architecture

`sunlight-ui::CursorShape` keeps the existing discriminants `0..=9` and appends
`NotAllowed=10`, `Crosshair=11`, and `Progress=12`. `sunlight-display` maps
those values through its existing `SET_CURSOR` handling and embeds the TGA
assets with `include_bytes!`. Software composition and the VirtIO hardware
cursor path both select the current busy frame. The animation is driven by the
existing 100 ms compositor maintenance wake-up; no new rendering or animation
subsystem is introduced.

## Validation

- `./tools/gen_cursors.sh`: PASS; all generated assets report 32×32 TGA.
- Busy-frame hashes: PASS; all eight frames are distinct and share one canvas
  and hotspot.
- `cargo check -p sunlight-display`: PASS (pre-existing repository warnings
  remain).
- `cargo check -p sunlight-ui`: PASS (pre-existing `target_os="sunlightos"`
  check-cfg warnings remain).
- `git diff --check`: PASS.
- Installed VM status: available and running, but its installed payload is
  generation 49 from revision `02b94a37d9c1…`; this change was not deployed,
  so native SunlightOS cursor behavior is **NOT RUN**.
- Arch/Wayland: the host session is Wayland, but `sunlight_ui::wayland` states
  that cursor requests are unsupported, so it cannot validate these compositor
  sprites. Asset rasterization and compositor compilation are the practical
  host checks performed here.

## Known limitations

- There is no runtime Light/Dark cursor asset selection because the compositor
  does not currently receive a cursor-theme preference.
- There is no runtime reduced-motion preference path; `wait.svg` is shipped as
  the static alternative for a future preference hook.
- Native VM qualification requires a deliberate build/deploy/verify cycle and
  was intentionally not performed against the existing installed generation.
