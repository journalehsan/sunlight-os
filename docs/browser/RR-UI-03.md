# RR-UI-03 — Rapid Rabbit browser controls

This milestone adds a trusted application menu, a native find bar, and address-bar loading feedback to Rapid Rabbit. The controls are owned by the browser chrome and are never inserted into the Golden Fish document.

Implemented behavior:

- The right side of the toolbar uses the shared `sunlight_icons::Symbol::Menu` glyph. The popup supports pointer opening, outside-click dismissal, Escape, Up/Down selection, and Enter activation. New tab, Find in page, zoom controls, and close-window are wired to existing browser state; Downloads, Settings, and History remain unavailable until their browser commands are available.
- Ctrl+F opens a bounded native find field. Search counts retained visible scene text, supports Enter and Shift+Enter navigation, Escape dismissal, focus restoration, active-match scrolling, and translucent scene overlays for matching text. Results are recomputed on query changes and navigation clears results for the previous document.
- Ctrl+Plus, Ctrl+Minus, and Ctrl+0 update the tab-local zoom setting and expose the current state to the menu model. Golden Fish does not currently expose a browser page-scale contract, so these controls do not claim layout-aware zoom yet. No screenshot magnification is used.
- While a navigation is pending, the address field receives a restrained amber indeterminate segment. The segment is removed when the existing navigation settles, fails, or is stopped. The current fetch API does not publish reliable transfer totals, so no fabricated percentage is shown.

Qualification run:

```text
cargo check -p rappid-rabbit --features dom --target x86_64-unknown-linux-gnu
cargo test -p rappid-rabbit --features dom --target x86_64-unknown-linux-gnu browser_ui_tests:: -- --nocapture
```

The focused browser UI suite passed, including menu dispatch, find count/lifecycle, pending-navigation progress state, and the existing responsive toolbar test. Existing workspace warnings remain outside this milestone. Linux Wayland screenshots, controlled fixture-server progress captures, native SunlightOS runtime, and protected generation 58 VM deployment were not run.

Deferred dependencies:

- Golden Fish needs a narrow layout/render scale interface that also updates hit testing, selection, scrolling, and retained scene geometry before page zoom can be qualified as genuine page zoom.
- Downloads, History, Settings, and About need existing browser commands or shared dialogs before they can be exposed as active menu entries.
- Find currently matches retained text render objects. Cross-node phrase matching and DOM mutation notifications need a document text index contract.
