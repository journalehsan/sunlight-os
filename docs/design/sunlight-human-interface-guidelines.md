# SunlightOS Human Interface Guidelines

**Sunlight HIG — Version 1.0 Draft** · SUNLIGHT-DESIGN-01 · December 24, 2026

This is the authoritative design guide for native applications, desktop
surfaces, graphical toolkit work and third-party integration. Use it for new
work and incremental modernization, whether written by a person or a coding
agent. Start with the user's task, inspect the closest working example, then
review the [implementation checklist](#implementation-checklist).

**Current** describes code at the review baseline (`4c7e8e9c3`) or explicitly
cited evidence. A source path establishes an implementation, not a guest
test. **Guidance** describes the preferred convention; document a departure
and the user need it serves. **Proposed** names describe possible designs,
not APIs, release commitments or prerequisites. Existing authorization,
protocol and [lifecycle rules](../desktop/lifecycle-shortcuts.md) govern.
Update the relevant reference and evidence when a proposal ships.

## Contents

1. [Design principles](#design-principles)
2. [Platform and application identity](#platform-and-application-identity)
3. [Window ownership and decoration](#window-ownership-and-decoration)
4. [Layout and navigation](#layout-and-navigation)
5. [Actions and menus](#actions-and-menus)
6. [Appearance and assets](#appearance-and-assets)
7. [Dialogs and operations](#dialogs-and-operations)
8. [Lists and visualization](#lists-and-visualization)
9. [Input and accessibility](#input-and-accessibility)
10. [Work area and scaling](#work-area-and-scaling)
11. [Performance and lifecycle](#performance-and-lifecycle)
12. [Authorization and user control](#authorization-and-user-control)
13. [Application design matrix](#application-design-matrix)
14. [Implementation checklist](#implementation-checklist)

## Design principles

- **Make the ordinary path short.** Show the current location, the work and
  the next useful action. Reveal advanced controls through Details, an
  inspector, menus and shortcuts. Keep professional commands discoverable.
- **Make behavior predictable.** Use the same names, symbols, focus rules
  and cancellation semantics across surfaces. A keyboard user should be
  able to complete the same task as a mouse user.
- **Let content lead.** Give space to the document, list or media. Use
  quiet surfaces, deliberate spacing and a small amount of warm Sunlight
  gold to show where the user is and what they can do.
- **Keep users in control.** Respect capabilities, explain consequences
  before destructive work, preserve edits on failure and offer a safe next
  step. Put technical diagnostics behind details.
- **Stay responsive at rest and under load.** Paint useful content early,
  bound memory and background work, and let an unchanged window sleep.
  Follow the desktop's window, session and resource ownership rules.

## Platform and application identity

**Current.** [Vortex Shell](../../services/sunlight-vortex-shell/src/main.rs)
owns the panel, dock and desktop experience. [Vertex](../architecture/sunlight-vertex-file-integration.md)
is its desktop file surface. The shell is distinct from Display and from
the [session manager](../session-manager/README.md). The
[application architecture](../apps/SunlightOS-Application-Architecture.md)
describes direction; check the actual launch path for each application.

| When working on | Inspect first |
| --- | --- |
| Window and event loop | [Native App, Window and WindowConfig](../../sunlight-ui/app.rs), [events](../../sunlight-ui/event.rs) and [layout](../../sunlight-ui/layout.rs) |
| Controls and styles | [Widget library](../../sunlight-ui/widgets/), [theme](../../sunlight-ui/theme.rs), [icon sources and loaders](../../sunlight-ui/image/) and [font roles](../../sunlight-ui/font/) |
| Desktop discovery | [Start Menu catalog](../../services/sunlight-vortex-shell/src/start_menu.rs), [search](../../services/sunlight-vortex-shell/src/search_palette.rs), dock entries and [shell application state](../../sunlight-shell-appstate/src/lib.rs) |
| Opening and launching | [Open resolver client](../../sunlight-libc/src/sun_open.rs), [execution client](../../sunlight-libc/src/sun_exec.rs) and [installation mapping](../architecture/sunlight-installation-manifest.md) |

**Guidance.** Preserve the registered App ID, launch aliases, supported file
associations and instance behavior. Audit display name, title, icon, search,
launcher and running indicator together. A title may show a document or
location; never identify an authority by title, icon or PID alone. Do not
give an owned progress window a second launcher identity. Check the actual
native or Helios packaging and permission path before adding a launcher.
Prefer an existing widget or a small local adaptation. Generalize when a
second use demonstrates the same interaction and lifecycle needs.

## Window ownership and decoration

**Current.** The [Display server](../../services/sunlight-display/src/main.rs)
includes window management, input routing and composition. Its
[decoration renderer](../../services/sunlight-display/src/decoration.rs)
draws system effects. Treat [GPU composition experiments](../architecture/sunlight-gpu-comp-05f.md)
as separately qualified work. Applications draw in client coordinates.

```mermaid
flowchart TD
    A[Application] -->|Title, size and supported configuration| D[Display]
    D --> W[Frame, controls, shadows and resize edges]
    D --> P[Geometry, stacking, activation and input routing]
    P -->|Client events and granted bounds| A
    A -->|Client pixels| C[Display composition]
    W --> C
    C --> S[Screen]
```

**Guidance.** Request a presentation; let Display decide geometry, movement,
focus, resize, window state and outer appearance. Give the window a useful
title. Keep navigation, document headers and playback controls inside the
client. Handle client focus and hit testing there. Never duplicate outer
borders, shadows, drag regions, title bars or system controls, or emulate
a window manager with client polling. A change of appearance does not
transfer input ownership or confer privileges.

### Profiles and current equivalents

[WindowDecoration](../../sunlight-ui/app.rs) has four server styles and an
opt-in client mode. The
[SGP definitions](../../ipc/src/lib.rs) encode decoration separately from
window type, state, border and material. `WindowConfig` selects decoration
at creation. `Window::configure_flags` sends a configuration word; Display
also reads state and border from it. Do not treat it as a single-property
setter. Preserve other applicable settings and follow the returned geometry.

| Design profile | Current mechanism or limit | Preferred use |
| --- | --- | --- |
| Standard | `Normal` | General desktop work, including Files, Edit and Preferences. |
| Compact | `CompactClose` or `CompactCloseMinimize` | Utilities; choose whether minimizing makes sense. |
| Minimal | No separate value. Clipman uses `HiddenOverlay`. | Short interactions and floating tools with a clear exit. |
| Overlay | `HiddenOverlay` lets Display reveal and hide compact chrome. It still uses compact title height. | Media controls may independently appear over the content. Keep keyboard recovery. |
| Dialog | `DIALOG` is a window type flag. Dialogs also use ordinary or overlay decorations. | Owned decisions and progress; specify the owner and modality separately. |
| Frameless | `BORDER_NONE` is a flag, not a general frameless profile. Fullscreen is a separate state. | Only for supported special surfaces with reliable exit and restoration. |
| Client Decorated | `Client` at creation, using `CLIENT_DECORATIONS` independently of the server style bits. | Integrated headers such as Rappid Rabbit's tab strip. |

In client mode the entire window is the client surface. Display reserves
no title or rim pixels. For floating application windows it clips the
surface and pointer hits to the standard rounded outline and draws the
ambient shadow and active focus glow. Maximized and fullscreen clients
retain square corners. Display retains focus, stacking, work-area geometry,
interactive movement and orderly close. The focused owner submits
`CLIENT_WINDOW_ACTION` with its window ID and action in words 0 and 1;
reply word 0 indicates acceptance. Drag requires a held, captured primary
press. Applications using the standard loop return a `WindowAction` from
`take_window_action`. The Linux runner uses the triggering Wayland button
serial for move and the compositor's configured state for maximize/restore.

**Compatibility today.** The [Helios desktop listener](../apps/helios-qt-production-wayland.md)
shares [Wayland protocol code](../../services/helios-wayland-fixture/src/protocol.rs)
that creates a `Normal` SGP window. Its advertised globals do not include
a decoration manager. [Window geometry](../apps/helios-qt-window-geometry.md)
and [size constraints](../apps/helios-qt-toplevel-constraints.md) do not
negotiate client-side decoration. A [Qt palette](../apps/sunlight-theme.md)
does not settle frame ownership either.

**Proposed.** Allow configurable, dynamic profiles and negotiated client
headers where both ends support them. Prefer a Display-owned outer frame
with the client rendering its interior header. Agree on one owner per
control, edge and hit region, including accessible names and keyboard
routes. On focus changes, resize, fullscreen entry and restore, keep
activation, bounds and system shortcuts under desktop policy. Preserve a
usable system frame by default. If a client cannot suppress duplicate
chrome, report the compatibility gap; do not infer mode from pixels, title
or toolkit. No new protocol is required by this guide.

## Layout and navigation

**Guidance.** Read this as a set of optional regions around a dominant
workspace. A calculator may need only its content below the system title.

```mermaid
flowchart TB
    T[System title bar] --- B[Application toolbar]
    B --- M
    subgraph M[Client workspace]
        direction LR
        L[Optional navigation] --- C[Main content] --- R[Optional inspector]
    end
    M --- S[Optional status bar]
```

The title identifies the window. The toolbar acts on the current view.
Navigation changes location; the main view owns selection and editing.
An inspector follows that selection. Status summarizes counts, state or
position without taking focus. Do not reserve a blank strip for any absent
region. Keep common actions stable when selection changes.

### Left navigation

**Current reference.** [Files](../../sunlight-files/src/main.rs) and its
[sidebar](../../sunlight-files/src/sidebar.rs) distinguish the current
directory from the focused row. Tab enters the rail; arrows and Home/End
move focus; Enter navigates. Ctrl+B and the toolbar toggle visibility.
[Files UI-01](../architecture/sunlight-files-ui-01.md) documents the
divider, collapsible groups and account preferences.

| Element | Suggested starting point in logical pixels | Files reference |
| --- | --- | --- |
| Width | 200–230 | 224 default; 148–340 when space allows, reserving 300 for content |
| Row | 36–44 | 37 for Places, 44 for storage |
| Symbol | 16–20 | Use the measured symbolic glyph within the row |

Use theme metrics and accessible hit targets first. Keep groups shallow
and collapsible. Use consistent symbols, short names, a gold accent plus
an active marker, subtle hover and a distinct focus outline. Scroll the
rail independently and reveal the focused row. Elide long labels at text
boundaries; make the full name available on hover and through a keyboard
path. Avoid duplicate destinations, large icons and empty fixed regions.

Provide a visible toggle and, where useful, a draggable divider with a
keyboard alternative. Clamp after resize. When space forces a collapse,
preserve the user's preferred width and visibility for later restoration.
Like Files, store validated width, visibility and group state in the
authenticated account namespace of [KV](../../sunlight-kv/). Save on
completed changes, not every pointer motion. Fall back to safe defaults
on missing or invalid data. Verify session reopen separately from reboot
persistence; durability depends on the backend.

### Right inspector

Use an optional, independently scrolling panel for file previews, metadata,
formatting, object properties, application details or diagnostics. Lead
with the selected object and group editable fields under clear headings.
For multiple selections, mark mixed values; never silently apply an edit
to a new selection. Cancel or discard late previews. Reclaim space when
empty. Allow hiding and resizing where useful; persist preferences as for
navigation. At narrow widths offer a details page or temporary panel with
a return path. Bottom panels suit logs, timelines, terminal output and
status details. Files currently puts its preview below the list.

## Actions and menus

**Guidance.** Put navigation first, frequent actions next, search or filter
where useful, then related view controls and a top-right hamburger menu.
Use it for less frequent commands, view options, Preferences, Help, About
and advanced tools. Keep the toolbar short. Retain text for unfamiliar or
consequential actions. Give every icon-only control a descriptive name and
tooltip where supported; provide a named keyboard route. Context menus
act on an explicit target and must not be the only route to a command.

Prefer this layout over a permanent menu bar for ordinary apps. Preserve
local menu bars and accelerators where large professional command sets
benefit. Never remove a useful command just to simplify the surface.
[Edit](../../sunlight-edit/src/main.rs) has local menu item specifications;
[Writer](../../sunlight-writer/src/main.rs) uses the toolkit's
[TwoPaneAppMenu](../../sunlight-ui/widgets/pro_app.rs). These are local
patterns, not a desktop action registry.

### Shared actions and optional Global Menu

**Proposed model.** Define an action once with a stable identifier,
localizable label, symbolic icon, shortcut, enabled and checked state,
optional submenu and application dispatch. Build menu order and groups
separately. A shortcut dispatches the same validated action even with no
menu open. For example, changing sidebar visibility should update the
View checkmark, button and saved preference together.

```mermaid
flowchart LR
    A[Application actions] --> M[Local menu model]
    A --> T[Toolbar]
    A --> K[Shortcut dispatch]
    M --> H[Hamburger or local menu bar]
    M --> C[Context menu]
    A -.-> P[Future command palette]
    M -.-> G[Optional shell Global Menu]
    G -.->|Invocation with window and revision| V[Application validation]
    H --> V
    T --> V
    C --> V
    K --> V
    P -.-> V
    V -->|If still allowed| E[Execute in application]
```

A future Global Menu, inspired by KDE Plasma and Ubuntu Unity, could
present the active window's model for Writer, development environments,
graphics and video editors or compatible third-party apps. It is optional.
Keep a usable local fallback when disabled, unavailable or restarting.
This direction requires neither a new service nor application migration.

Bind publication and invocation to authenticated IPC, session, application
instance, active window and model revision. On focus change withdraw the
old model. On termination discard it; after shell restart request a fresh
publication. Reject stale actions, unknown IDs and changed selections.
Recheck enabled state, arguments and capabilities in the owner and enforce
authorization at the service. The shell cannot approve an operation.

## Appearance and assets

### Color and hierarchy

**Current versus reference.** These RGB values come from
[`Theme::sunlight_dark` and `Theme::sunlight_light`](../../sunlight-ui/theme.rs).
The last column is design guidance for comparison, not replacement
constants. The mapping suggests roles, not the exact fill of every widget.

| Role | Existing field | Dark | Light | Dark design reference |
| --- | --- | --- | --- | --- |
| Window | `bg` | `#121214` | `#F2F2F5` | `#191A1C` |
| Sidebar | `panel` | `#1C1C1F` | `#FFFFFF` | `#202124` |
| Card | `panel_alt` | `#222226` | `#EBEBEF` | `#222326` |
| Divider | `border` | `#353540` | `#CCCCD6` | `#393C43` |
| Sunlight gold / amber | `accent` | `#FFA500` | `#E68A00` | `#F5B532` |
| Primary text | `text` | `#F0F0F0` | `#111111` | `#F3F4F6` |
| Secondary text | `text_muted` | `#C8C8D2` | `#3F3F4A` | `#B8BBC4` |

Use the supplied theme, including `chrome`, `text_on_accent`, icon roles
and `ok`, `warn`, `danger` and `danger_text`. Avoid hardcoded component
palettes. Use gold sparingly for primary activity, navigation, focus,
selection and progress. Pair green success, orange warning or pause and
red failure or destruction with a label, symbol or change of shape.
Check text, selected rows, disabled controls, focus and hover in both
themes. **Proposed** semantic families such as `surface.sidebar`,
`focus.ring`, `state.warning` and `chart.memory` could separate intent from
palette choices; these are not Rust field names.

### Typography and geometry

Prefer existing [sun-font](../../sun-font/src/lib.rs) roles and
[toolkit text measurement](../../sunlight-ui/font/mod.rs). Check the
[font backend and coverage](../graphics/font-backend-architecture.md)
for the active build. Inter and Fira Code are useful references for UI
and monospace respectively. Measure and draw with the same face, fallback,
baseline and cluster handling.

| Content | Treatment |
| --- | --- |
| Window title | Supply a concise name; Display styles the frame. |
| Page and section headings | One strong page title where needed, then smaller or medium-weight section labels. Avoid repeating the window title. |
| Body, secondary text and captions | Use readable body type for decisions. Lower emphasis for context and units without hiding critical information. |
| Tables and measurements | Align headers with values; right-align quantities, use tabular digits or measured fixed columns for changing values and money. |
| Code and terminal | Preserve monospace alignment, cursor position, selection and terminal cell widths. |

Start with **4, 8, 12, 16, 24, 32** logical pixels: smaller steps within a
group, larger ones between groups. Try 4–8 for control radii and 6–10
for cards. Fit the active metrics. Prefer whitespace and alignment to
repeated dividers, gradients, shadows, decorative rounding or nested cards.

### Icons and cursors

Use the [semantic icon API](sunlight-icon-system.md) for new standard actions.
Check the actual physical size and selected, disabled and focused contrast.
Keep launcher and document identity in the color theme.

Use color for application identity, launchers, folders, file types,
desktop objects and media thumbnails. Use small, theme-tinted symbolic
icons for toolbars, navigation, menus and system controls. Prefer existing
[UI symbols](../../sunlight-ui/font/ui_symbols.rs). Preserve scalable
[theme sources](../../sunlight-ui/image/icon_theme.rs); use the consumer's
supported [SVG/TGA path](../../sunlight-ui/image/icon.rs) or
[monochrome masks](../../sunlight-ui/image/mono_icon.rs). Reuse bounded
rasters at the target size. A source asset alone does not install an icon.

Use [CursorShape](../../sunlight-ui/app.rs) through `set_client_cursor`
or `Window::set_cursor`. Choose `Pointer` by default, `Text` for selection,
`Hand` for links, `ResizeHorizontal` or `ResizeVertical` for splitters,
and `ResizeNwse` or `ResizeNesw` for appropriate diagonals. Leave frame
edges to Display. Use `Wait` only while input really must wait; show
background progress separately. Use `Move` for a supported drag and mark
the valid drop target. Do not draw fake pointers or promise unsupported
drops. Restore the cursor on exit and cancellation.

## Dialogs and operations

**Guidance.** Use inline feedback for correctable field errors and a
[notification](../../ipc/src/lib.rs) for nonblocking information, such as
completion elsewhere. Keep failures requiring a decision available in
the owning view. Do not use a transient notification as consent, a
receipt of durable storage or the sole recovery path.

- **Confirmation:** interrupt only for a real choice. Name the object,
  scope and consequence. Use verbs such as Delete or Keep Both. Keep
  Cancel adjacent to the primary action in the established dialog order.
  Give destructive decisions a safe default; Enter activates only the
  intended default and Escape cancels where safe.
- **Open, Save and properties:** reuse [DialogClient](../../sunlight-dialogs/src/lib.rs)
  and [dialogd](../../services/sunlight-dialogd/src/main.rs) for supported
  file and folder choices. Preserve the original selection on cancel.
  Use nonmodal properties for inspection; distinguish applied, pending
  and discarded edits. Scope modality to the blocked task, restore focus
  to its initiator and avoid nested prompts.
- **Error:** say what failed, what changed and what can be done. For
  example, “Couldn’t copy Report. The destination is read-only. Choose
  another folder.” Offer Retry only after reconciling the previous attempt.
- **Authentication:** use the [trusted authorization path](#authorization-and-user-control).
  A system-provided file chooser or ordinary confirmation grants no elevation.

### Sunlight File Operations

**Current reference.** The [transfer window](../../sunlight-ui/transfer_window.rs)
and [progress view](../../sunlight-ui/transfer_view.rs) are shared by Files
and Vertex. [FILES-OPS-01](../architecture/sunlight-files-ops-01.md)
records partial qualification. The owning process runs the worker. Short
successes can finish without opening a window; errors and conflicts bypass
the delay. Compact presentation retains history without repainting the
graph. Details visibility is process-local.

**Guidance.** Show the operation, target, current item and confirmed count.
Show preparation without a percentage until totals are known. Offer
details for throughput, elapsed time, remaining work and a justified ETA.
Count confirmed writes separately from published files. A rename may
have item progress but no byte rate. Reserve 100% for confirmed success.

Keep the window responsive. Distinguish Pause requested, Paused,
Cancelling and Cancelled. Hide unsupported controls; for example, the
current transfer conflict flow supports Skip and Keep Both, not Replace.
Minimizing progress does not stop the job. Closing the progress surface
must not orphan work. When closing Files with active work, confirm the
consequence, stop admission, settle accepted mutations and reconcile the
clipboard. Explain any partial result: an already published file can
remain after cancellation. Never promise rollback or durable storage
without evidence.

## Lists and visualization

Use [tables](../../sunlight-ui/widgets/table.rs) for comparable details,
grids for visual choice and [trees](../../sunlight-ui/widgets/tree_view.rs)
for real hierarchy. Keep headers aligned while scrolling. Indicate the
sort key and direction, use stable tie breaking, and preserve selection
by identity during refresh. Separate the focused row from selection.
Make multi-selection counts and context menu scope explicit. Allow column
resizing where useful; protect the identifying column and units first.

Keep search editable and filters visible and reversible. Distinguish
loading, an empty collection, no matches, lack of permission and failure.
Offer a relevant next action such as Clear filter. Preserve scroll position
on refresh and bring keyboard focus into view. Page large collections.

| Measurement | Recommended display |
| --- | --- |
| CPU | Gold activity line. Label per-core versus aggregate percentages and the denominator. |
| Memory | Purple; identify used, total and units. Distinguish physical pages from virtual mappings. |
| Storage | Blue; separate capacity from read/write rates. |
| Network | Green or teal; label receive and transmit and distinguish bits from bytes. |
| File transfer | Confirmed bytes per active second, item counts and a separately labeled completion indicator. |
| Resource history | Label the time span, sample interval, units, scale and series. Keep a bounded rolling history. |

Prefer reusable native plotting components after checking availability.
Use thin lines, subtle area fills, muted grids and readable legends. Keep
fixed scales for bounded percentages and a labeled, stable adaptive range
for rates. Use elapsed time, handle counter resets and break lines at
missing samples. **Zero** is a measurement. **Missing** means no sample
for that interval; **stale** shows the last value with its age;
**unavailable** states why the source cannot report. Never invent telemetry,
interpolate over gaps as fact or imply that a paused transfer is idle traffic.

## Input and accessibility

**Current contract.** Follow [desktop lifecycle shortcuts](../desktop/lifecycle-shortcuts.md)
and [repository instructions](../../AGENTS.md#desktop-lifecycle-shortcuts).
Use `sunlight_ui::DesktopShortcut` for application bindings. Support is
application-specific; a recognized chord does not implement an action.

| Shortcut | Meaning and scope |
| --- | --- |
| Ctrl+N | New window where supported. Give New Document a separate route if distinct. |
| Ctrl+T / Ctrl+Shift+T | New tab / reopen a closed tab where supported. |
| Ctrl+Tab / Ctrl+Shift+Tab | Next / previous tab. |
| Ctrl+W | Close the active tab, including its document if applicable. Never bind it to closing a non-tabbed window. |
| Alt+F4 / Ctrl+Q | Display requests focused-window close / application requests orderly quit. Preserve confirmation and cancellation. |

[Terminal](../../services/sunlight-terminal/src/main.rs) can close its
window when the last tab closes. Preserve foreground PTY input, including
Ctrl+C and application-owned chords. Keep terminal tab switching and
Display close available. Do not replace guest or terminal shortcuts with
generic editing bindings.

**Preferred contextual bindings**, where supported:

| Shortcut | Action |
| --- | --- |
| Ctrl+O / Ctrl+S / Ctrl+F | Open / Save / Find |
| Ctrl+C / Ctrl+X / Ctrl+V / Ctrl+A | Copy / Cut / Paste / Select All |
| Ctrl+Z / Ctrl+Shift+Z | Undo / Redo |
| F2 / F5 | Rename selected item / Refresh |
| Escape | Dismiss the topmost transient or safely cancel; never silently discard work. |
| Tab / Shift+Tab | Traverse focus forward / backward, respecting editors that accept tabs. |
| Ctrl+Shift+P | **Proposed** command palette where unclaimed; not a global binding. |

Make focus visible independently of hover and selection. Traverse in task
order, keep focused controls in view and return focus after dismissal.
Offer keyboard alternatives to pointer-only menus, dragging and hover.
Make the whole row or button clickable, with space between unrelated
targets. Explain unavailable choices. Check contrast, readable type and
meaning at enlarged text sizes. Avoid flashing and honor reduced motion
where available; make animation dispensable.

**Limits and direction.** Local focus, tooltips and text handling vary.
Do not assume a desktop accessibility tree, screen reader integration,
system motion preference or complete script support. Supply visible names
and use semantic labels where available. Keep strings localizable; allow
expansion, Unicode clusters, fallback glyphs and mixed text and numbers.
Test real shaping, bidirectional text, selection, cursor movement and
right-to-left navigation before claiming support. Plan for mirrored
directional controls without reversing numbers or media timelines.

## Work area and scaling

**Current.** [Display metrics](../../ipc/src/display_metrics.rs) include
`scale_fp` with `SCALE_FP_ONE` representing 1×. Some decoration calculations
use scale. This is not general automatic HiDPI layout. Use actual client
bounds after configuration and resize. For initial placement account for
the panel, dock and frame as applicable; do not subtract reservations
again from a granted client area. Measure fonts and hit regions together.

**Guidance.** These are review scenarios, not guaranteed display modes or
minimum window sizes. Test restored windows as well as maximized ones.

| Screen | Check |
| --- | --- |
| 800×600 | Complete the core task with panels collapsed. Scroll to every dialog action. |
| 1024×768 | Toggle navigation and reach overflow without covering the selection. |
| 1280×720 | Check short work areas, bottom controls, menus and status. |
| 1366×768 | Check long labels and split panes with the desktop visible. |
| 1920×1080 | Use extra space for content; keep line lengths and targets readable. |
| Higher, where supported | Check scale, raster quality, text baselines and pointer alignment. |

On width pressure, move the inspector to Details, collapse navigation
behind a reachable toggle and move secondary commands into overflow.
Keep the primary action visible and scroll content before increasing the
minimum size. Reflow on resize, retain selection and restore user choices
when space returns.

## Performance and lifecycle

- **Start and paint.** In the standard [App loop](../../sunlight-ui/app.rs),
  `view` runs before `on_ready`. Paint a useful shell, then schedule bounded
  work. The ready hook is not a worker. Keep blocking file operations,
  directory scans, decoding and unnecessary IPC out of painting and input.
- **Idle.** Wait for events or real deadlines. Coalesce invalidations,
  repaint only changed regions where supported and stop animation or
  sampling when unnecessary. Do not spin, repeatedly poll for unchanged
  state or wake a static view just to redraw it.
- **Bound resources.** Stream large files, page lists and cap histories,
  image caches, queues and concurrency. Size worker stacks from observed
  need. Avoid large eagerly backed heaps. Apply backpressure and discard
  results from superseded work. See the [audio memory study](../architecture/sunlight-audio-mem-01.md)
  for playback and shutdown measurements on 512 MiB guests.
- **Close in order.** For the standard loop handle `App::close_requested`
  before requesting final close. Custom loops must manage each window's
  close request and acknowledgment; distinguish closing one window from
  quitting the app. Stop new jobs, settle or safely cancel existing work,
  release workers, descriptors and shared surfaces according to ownership,
  and respect logout and [shutdown ordering](../architecture/sunlight-shutdown-01.md).
  A disappeared window alone does not prove cleanup.

**Measurement reference.** [FILES-UI-01A](../architecture/sunlight-files-ui-01a.md)
reports 320.984 and 320.992 MiB of tracked desktop memory in five matched
release pairs before opening Files (offline SeaBIOS Q35, two KVM vCPUs,
2 GiB RAM, 1280×720, eight seconds settling). This roughly 321 MiB desktop
observation is neither an application limit nor an RSS estimate. In a
separate matched comparison, batching Places checks and deferring discovery
helped reduce median first visible time from 230 to 150 ms.

Hold image profile, hardware, fixtures, resolution, workload and observation
windows constant. Compare multiple runs before and after: first useful
frame, input latency, idle wakeups and CPU, repaint and IPC counts, peak
and settled memory and retention after close. Separate host QEMU cost from
guest process cost, physical use from virtual mappings and measured values
from estimates. Exercise 512 MiB where the workload permits. State missing
measurements and regressions explicitly.

## Authorization and user control

Follow the [ownership boundaries](../architecture/ownership-boundaries.md).
The UI explains a decision; the service enforces it. Hide operations the
caller must not discover. Disable known but temporarily unavailable actions
with a useful reason. Recheck every invocation, including shortcuts and
menu actions, against the live target and authorization. A visible or
enabled button is never proof of permission.

- Use the approved VFS, [Service Manager](../../services/sunlight-sm/)
  and session interfaces. Do not bypass protected resources, substitute
  arbitrary process termination for service management or infer rights
  from a launcher entry.
- Application dialogs own unsaved changes, conflicts and ordinary choices.
  Only the authorized system path may request trusted credentials or
  consent. Never imitate UAC, collect credentials in a substitute prompt
  or expand one approval to another operation, identity or session.
  [UAC-GUI-01B](../architecture/sunlight-uac-gui-01b.md) covers restricted
  filesystem consent tests; ordinary Alpha refused graphical consent.
  It does not qualify general graphical elevation or capture isolation.
- Bind asynchronous results to the operation, target and current view.
  Reconcile confirmed effects even if the user has navigated away. The
  [Files navigation generation](../architecture/sunlight-files-ui-01a.md)
  prevents a late mount from redirecting a newer view. On denial, timeout
  or unknown completion, preserve edits and report what is known. Check
  authoritative state before retrying or claiming success.

## Application design matrix

**Current baseline.** Links point to implementation unless marked design.
These are examples, not compliance scores. Except where noted, the windows
below use `Normal`. Check the current checkout before changing a surface.

| Application | Observed implementation or status |
| --- | --- |
| [Sunlight Files](../../sunlight-files/src/main.rs) | Toolbar, left navigation, paged listing, context actions, bottom preview and status. |
| [Sunlight Terminal](../../services/sunlight-terminal/src/main.rs) | Tab bar and PTY grid with foreground input ownership. |
| [Sunlight Edit](../../sunlight-edit/src/main.rs) | Toolbar, hamburger, text editor and status. Start Menu: Text Editor. |
| [Sunlight Writer](../../sunlight-writer/src/main.rs) | Document canvas, formatting, two-pane application menu and status. |
| [Calculator](../../sunlight-calculator/src/main.rs) | `CompactCloseMinimize`, keypad, display and menu button. |
| [Sunlight Calendar](../../sunlight-calendar/src/main.rs) | Date toolbar, month view, sidebar and popup actions. |
| [Sunlight Reminders & Tasks](../../sunlight-reminders/src/main.rs) | Sidebar filters, task list, detail area and editor. |
| [System Preferences](../../services/sunlight-control-panel/src/main.rs) | Grouped grid and individual pages. Start Menu: Settings. |
| [Tasks Monitor](../../services/sunlight-tasks/src/main.rs) | Processes and Cores views, sorting, filter and status. Start Menu: Task Manager. The shell's [System Monitor card](../../services/sunlight-vortex-shell/src/sidebar.rs) is separate. |
| [Melody Mina](../../melody-mina/src/main.rs) | Playlist, playback controls and seek state. |
| [Sunlight Scene](../architecture/sunlight-media-audit.md#sunlight-scene) | **Design only** at this baseline. The media backend is not a shipped Scene window. |
| [Sunlight Clipman](../../sunlight-clipman/src/main.rs) | `HiddenOverlay`, clipboard history, keyboard selection and dismissal. |
| [Rappid Rabbit](../../rappid-rabbit/src/main.rs) | Client decorations, integrated navigation and tabs, address toolbar, page area and developer tools. |
| [Sunlight File Operations](../../sunlight-ui/transfer_window.rs) | Owned progress window with compact and detailed content; not a standalone app. |

**Preferred direction.** “None” means no dedicated region by default.
“Menu” means a local hamburger unless otherwise specified. Status can be
inline instead of a bar. Choose by workflow, not by application size.

| Application | Profile | Toolbar and menu | Left navigation | Right inspector | Status and special interaction |
| --- | --- | --- | --- | --- | --- |
| Files | Standard | Navigation, location, view, menu and context | Default, toggleable | Optional preview | Counts and activity bar; preserve selection across refresh. |
| Terminal | Standard | Tabs first, compact menu | Optional sessions | None | Inline tab state; protect PTY keys and cell sizing. |
| Edit | Standard | File actions, Find, menu and text context | None | Optional details | Position and edit state bar; confirm unsaved changes. |
| Writer | Standard | Formatting plus rich local menu or menu bar | Optional outline | Optional properties | Page and selection bar; keep the canvas prominent. |
| Calculator | Compact | Keypad plus small menu | None | Optional history | Inline result and errors; prioritize keyboard entry. |
| Calendar | Standard | Date navigation, Today and menu | Calendars or dates | Optional event | Inline date; retain selected day across views. |
| Reminders | Standard | Add, filter and menu | Lists and filters | Task details as needed | Inline counts; preserve unfinished edits. |
| System Preferences | Standard | Page navigation, search and menu as needed | Categories | Usually none | Inline apply or error state; explain permissions. |
| System Monitor | Standard | Search, interval, view and menu | Dashboard sections | Optional selection details | Sample freshness bar; validate the live target before acting. |
| Melody Mina | Standard | Transport and menu | Optional library | Optional queue | Inline timeline; distinguish requested and confirmed seek. |
| Scene | Standard, future Overlay | Adaptive transport and menu | Optional playlist | Optional media details | Inline time; reveal controls by keyboard and restore after fullscreen. |
| Clipman | Minimal | Direct actions, context if needed | None | None | Inline empty or error state; keyboard select and dismiss. |
| Rappid Rabbit | Standard | Navigation, address, menu and context | Optional bookmarks | Optional developer tools | Inline load and trust state; preserve address entry. |
| File Operations | Dialog | Direct controls and Details, no menu needed | None | None | Inline progress and conflicts; keep cancellation and ownership explicit. |

## Implementation checklist

Use this in the change description or qualification record. Mark each
applicable item **PASS**, **PARTIAL**, **BLOCKED** or **NOT_RUN** with
evidence or the gap. Use **N/A** with a short reason for irrelevant items.
Record deliberate deviations, their user benefit and the fallback.

- [ ] **Identity:** verify display name, preserved App ID, native icon,
  launcher, search, file associations and running-window identity.
- [ ] **Window:** verify frame ownership, activation, focus return, movement,
  resize, maximize, fullscreen restore and the correct close path.
- [ ] **Layout:** check toolbar and overflow, optional navigation and
  inspector, saved preferences, unclipped content and reachable controls.
- [ ] **Appearance:** check both themes, contrast, measured typography,
  spacing, icons, cursor feedback, long names and international text.
- [ ] **Interaction:** complete the task with keyboard and pointer. Check
  focus order, shortcuts, search, context targets, disabled states and errors.
- [ ] **Authority:** exercise denial, cancellation, stale completions and
  partial failure. Confirm data survives and reported results match the owner.
- [ ] **Resources:** compare idle CPU, memory, wakeups, repaint and IPC,
  event-loop response under load and cleanup after repeated close.
- [ ] **Hosted checks:** run relevant layout, state and action tests. Record
  their scope separately from native results.
- [ ] **Native checks:** launch through the intended entry point and perform
  the task. For significant visual changes capture genuine guest or hardware
  screenshots in both themes where possible. Record build, resolution,
  scale, state and any unavailable evidence.
- [ ] **Small displays:** exercise the [work area scenarios](#work-area-and-scaling),
  including low resolutions and resized windows. Record what was tested.
- [ ] **Lifecycle:** exercise ordinary close and cancelled close, window
  detachment, worker or PTY settlement and process cleanup as applicable.
  Check logout and shutdown regressions when ownership or active work changes.
