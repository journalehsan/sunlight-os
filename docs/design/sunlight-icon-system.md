# Sunlight Icons

Follow the [HIG](sunlight-human-interface-guidelines.md) for native controls, focus,
work areas and reserved gold. Use a recognizable color identity for applications,
folders, MIME types, locations, devices and settings categories. Prefer a short
text label plus a single symbolic action at 16 px in menus, 18–20 px in rails
and 20–24 px in toolbars. Keep accessible names on the control, independent of
its artwork. Never paste PUA characters into user text.

## Application contract

The default Alpha pack is Monitor. Files builds separately with the
`files` feature and `packs/files.txt`; use generated `files::Grid_20`
bindings and scoped ColorIcon lookups. Ready thumbnails take precedence.
See [Files qualification](../architecture/sunlight-icons-03.md). Enable
`gallery` for production discovery at 24 px, or `viewer` only for development.
Use `sunlight_icons::monitor::Search_18` with an 18 px square and
`Provider::Tabler` in Monitor. Generated bindings disappear at compile time if
their declaration is removed. See [production packs](../architecture/sunlight-icons-02.md).

The no_std crate sunlight-icons exposes Symbol, Provider and ColorIcon. Example
with a sunlight_ui Canvas and Theme:

~~~rust
use sunlight_icons::{Symbol, Provider, ColorIcon};
use sunlight_ui::Rect;
// With the gallery feature:
let bounds = Rect::new(10, 10, 24, 24);
Symbol::Search.draw(canvas, Provider::Tabler, bounds, theme.icon_foreground);
let (folder, fallback) = ColorIcon::resolve("Places", "directory");
folder.draw(canvas, Rect::new(40, 8, 24, 24));
~~~

Use Symbol::lookup for stable case-insensitive IDs. Color keys are case-sensitive
and scoped to Applications, Places, Devices, MIME or Categories. Use lookup to
preserve existing artwork on a miss. Resolve returns a generic MIME asset and
a fallback flag. Provider selection is explicit until a family is chosen.
Use theme.icon_foreground, accent_hover, text_on_accent, icon_disabled, accent,
warn, danger or ok for normal, hover, selected, disabled, focus, warning,
destructive or success, checking contrast against the actual surface. Identical
alpha coverage is reused. Never recolor a full-color identity as a mask.

Pass square physical bounds after applying the owner's display scale. Exact
physical sizes in the viewer: 12, 14, 16, 18, 20, 24, 32 and 48.
Production supports only declared pairs. Unsupported sizes or unavailable
symbols return false and draw a visible help mark. UiSymbol uses its intrinsic
bitmap, centered without enlargement. Do not claim a 48 px bitmap sample from
a 12 px glyph. Comparison shows explicitly unavailable cells.

## Help Center page contract

For production, iterate `sunlight_icons::gallery::catalog(Some("Applications"), "term", 24)`
or pass None and an empty query for all available previews. Use name, category,
source, bytes, example and render on each Preview. Examples assume imports
and a matching rect, ink and canvas. The gallery needs no clipboard or app host.

For development only, enable the viewer feature and own one sunlight_icons::viewer::Viewer::default()
per page. Forward App::view on a page-local canvas, App::update with translated
pointer coordinates and focused keyboard events, and App::window_event on resize.
Honor the redraw bool. The host owns decoration, routing, quit, theme integration
and the lifetime of the page. Drop the state on close; there is no worker, VFS
scan, subscription or mutable raster cache. The standalone host uses the Monitor
launcher in development builds; it creates the viewer before telemetry setup.

Ctrl+1–8 selects All, Symbolic, Color, Applications, Places, Devices, MIME and
Categories. Ctrl+F searches names, aliases and provider names; Escape clears the
query. Use arrows, Home/End, Page Up/Down or wheel. F2 cycles family, F3 compares,
F4 switches preview palette, F5 cycles physical sizes, F6 switches list/grid.
Ctrl+B toggles navigation; drag its divider. Ctrl+I requests the inspector where
space permits. The menu copies a name or Rust expression through the system
clipboard. A narrow view suppresses details. The preview palette is page-local;
preferences do not persist. No independent Help Center registration yet.

F7 inspects Monitor resources by physical size (F5). Ctrl+C, Ctrl+N and Ctrl+U
in this development utility copy ID, canonical source name and Rust usage.
Before shipping another consumer, select a minimal asset set at build time.
Keep specialized cursors, logos, emoji, terminal shaping and
application artwork under their existing owners.
