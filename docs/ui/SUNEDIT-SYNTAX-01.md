# SUNEDIT-SYNTAX-01

[Measurements and qualification data](SUNEDIT-SYNTAX-01-results.json) accompany this change.
The starting editor already included [UI-01](../apps/SUNEDIT-UI-01.md) and
[ENGINE-01](SUNEDIT-ENGINE-01.md). The commits start from 572ee5a7c.

## Architecture audit and library decision

The native executable uses the bare x86_64-unknown-none target, user-space
linker script, libc allocator and no_std. The native std overlay used by
some applications is a different build path. Linux Wayland supplies the same
Canvas and events, with its own keyboard, timing and clipboard adapters.
Neither host requires a syntax thread or runtime grammar installation.
The comparisons below are architectural estimates except for the selected
implementation. There are no size or timing claims from builds of rejected
backends.

| Candidate | Native cost and maintenance | Incremental model and coverage |
| --- | --- | --- |
| [Syntect 5.3](https://github.com/trishume/syntect), MIT | Rust std, serialized definitions, regex caches and scope stacks. Oniguruma adds C, fancy-regex avoids it but still needs a larger dependency and runtime change. | Mature Sublime grammars, saved parse and scope states per checkpoint. Additional syntax packs and their licenses need review for missing languages. Regex work varies by input. |
| [Tree-sitter](https://github.com/tree-sitter/tree-sitter), MIT core | C runtime, generated parser tables per language, sometimes external scanners, native allocator and C build integration. Retained trees and query state cost memory, especially across tabs. | Excellent incremental subtree reuse and broad grammar ecosystem. Maintain query files, ABI compatibility and licenses separately for every grammar. |
| [Rubricate 0.2](https://crates.io/crates/rubricate/0.2.0), MIT | Small no_std Rust iterator, no allocation or C. | Linear token stream, only Text and JSON in this release. No suitable resumable multiline language collection. |
| [syntax-highlight 0.1.0](https://crates.io/crates/syntax-highlight/0.1.0), MIT or Apache-2.0 | Pure Rust, alloc and no dependencies. Static keyword tables and short-lived per-line vectors. Smaller project with less grammar depth and a local C-family adaptation to maintain. | Explicit four-byte line state, borrowed spans, most required lexers included. Limits on individual lines and slices keep repeated work local. |

A temporary call to the upstream Rust highlighter linked in the release
editor with the normal service flags before adoption. The probe was removed.
The [vendor record](../../tools/vendor/syntax-highlight-0.1.0/SUNLIGHT.md)
pins the crates.io checksum and local changes. Both licenses are included.
Use the MIT grant. When upgrading, check the C-like scanner patch, token
boundaries and upstream integration tests. No grammar downloads, C library,
new process, system settings mutation or kernel change.

## Provider and embedding

Enable the optional `editor-syntax` feature on sunlight-ui. Schemes work
without it. The original widget constructors and default painting still work.
Each tab owns one [provider](../../sunlight-ui/widgets/syntax.rs) alongside
its EditorDocument. TextBuffer retains normalized UTF-8 lines and logical
scalar positions. Existing history, save points and encoding own all text
changes. The provider reads borrowed lines and calls only the document's
decoration setter. No colors are serialized with a file.

```rust
use sunlight_ui::{Canvas, Rect, Theme, widgets::{
    EditorDocument, editor_scheme::EditorScheme, syntax::{Language, SyntaxProvider},
}};

fn paint(doc: &mut EditorDocument, provider: &mut SyntaxProvider,
         canvas: &mut Canvas, bounds: Rect, theme: &Theme, path: &str) -> bool {
    let language = Language::detect(path, doc.buffer().line(0).unwrap_or(""));
    let scheme = EditorScheme::follow(theme);
    let rows = doc.widget(bounds).visible_line_count();
    let pending = provider.update(doc, language, &scheme, rows);
    doc.widget(bounds).with_gutter_width(48).with_current_line()
        .with_scheme(&scheme).draw(canvas, theme);
    pending
}
```

Retain the provider across frames. Schedule another tick while pending.
Use the same font for measuring and painting. Select Language::Plain to
remove this layer. Reserve layer ID 0x53594e for syntax. Other IDs, search
and selection remain independent. Palette resolution maps semantic tokens
to foreground ranges and editor-only surfaces. The existing indexed layer
and visual selection geometry handle clipping and mixed-direction runs.

* Revision tokens are process-unique. An adjacent edit drops changed rows.
  A one-line edit with unchanged outgoing state keeps the verified suffix.
  Changed state or structural edits truncate the verified prefix at the
  edit. Subsequent lines are checked up to the viewport, including their
  incoming state. Missed revisions and language changes reset the cache.
  The editor rejects late layers. No worker queues can accumulate.
* Each pass allows 256 lines and 16 KiB plus one edited-line comparison.
  Retain up to 32,768 outgoing states (128 KiB), 96 visible rows with up
  to 48 non-plain tokens each and 1,024 foreground decorations. Limits are
  per document. Offscreen lines retain only state. Colors can change
  without re-lexing. No reinstallation on unchanged caret-only frames.
* A line over 2,048 bytes ends analysis there, including its suffix until
  shortened. A viewport ending beyond the state cap falls back to plain.
  Excess spans stay uncolored. General editing remains available. The app
  still opens files up to 512 KiB. Large measurements bypass file I/O.
  The Fira fast path clips printable ASCII to visible cells with overhang
  before rasterizing. Shaped text keeps full-line layout. Long mixed-script
  lines, extensive selection and full searches still cost more.

## Languages and controls

The right status field and View → Language share the same picker. Automatic
uses known basenames, extensions, then a bounded interpreter line including
env -S. Explicit Plain Text suppresses detection. Supported modes are Rust,
C, C++, Python, JavaScript, TypeScript, HTML, CSS, JSON, TOML, YAML,
Markdown, Shell / Bash, SQL, XML, INI, Diff / Patch and Plain Text.
Examples include Cargo.lock, .bashrc, .gitconfig, .hpp, .yml and .patch.
XML uses HTML lexical rules. INI extends TOML with semicolon comments.
C and C++ use the upstream C-like scanner with language-specific vocabulary.
These are lexical approximations. Nested Rust comments, raw Rust strings,
Python triples, JS templates, markup comments and Markdown fences carry
state. Shell heredocs, TOML triples, YAML block scalars, C++ raw strings,
full XML namespaces and embedded languages are incomplete. No semantic
symbol resolution, diagnostic producer or language server.

View → Editor color scheme previews on hover or arrow navigation. Click
or Enter commits, Escape or focus loss cancels. The dot marks the saved
choice. View also toggles highlighting and resets the global editor settings
and current language. Fixed schemes leave chrome alone. Follow system
resolves the supplied UI theme each frame, including the existing light
switch. Window::run currently supplies dark by default and has no separate
global appearance change subscription.

[Preferences](../../sunlight-edit/src/preferences.rs) use the existing
authenticated KV SHM client, with versioned account:<uid>:edit: data for
scheme and toggle. A path suffix stores the manual choice for a named
document. Untitled overrides stay local until Save As. Invalid values
fall back to defaults. Failed writes leave the in-memory choice active.
Preferences are read on launch and file open, with no cross-window broadcast.

## Palette sources

[EditorScheme](../../sunlight-ui/widgets/editor_scheme.rs) separates
background, text, syntax roles, gutter, numbers, current line, selection,
caret, search, diagnostics and additions/deletions. Sunlight Light and
Dark use the toolkit's canvas, ink and warm accents. Other schemes map
upstream RGB values to local roles with derived surfaces and blends.
The notices are included under [palettes](palettes/).

* [Dracula](https://draculatheme.com/contribute), Dracula Theme, MIT
* [Nord](https://www.nordtheme.com/docs/colors-and-palettes), Sven Greb, MIT
* [Catppuccin Latte and Mocha](https://catppuccin.com/palette/), Catppuccin, MIT
* [Gruvbox Light and Dark](https://github.com/morhetz/gruvbox), morhetz, MIT/X11
* [Solarized Light and Dark](https://ethanschoonover.com/solarized/), Ethan Schoonover, MIT
* [Tokyo Night](https://github.com/folke/tokyonight.nvim), Folke Lemaitre, Apache-2.0, adapted color mapping
* [One Dark](https://github.com/atom/one-dark-syntax), GitHub Inc., MIT

## Hosted qualification

Linux x86_64 passed 22 editor tests across library and binary, including
the pre-existing editor regressions. UI library passed 312 tests with app,
rich-label, svg and editor-syntax, and 314 with wayland-keyboard added.
The separate ignored clipboard test passed on virtual KWin with a private
runtime directory, D-Bus session and wl-clipboard. The two_editors example,
default-feature bare UI check and 18 upstream lexer tests passed. This
covers shared Wayland components, without porting the native executable.

The three provider tests cover detection and token output across the whole
list, malformed fragments, Persian and emoji, CRLF, changed multiline
state, skipped transitions, stale rejection, independent sessions, colors,
large scroll jumps and long lines. The app tests exercise status selection,
tabs, preview cancellation, application, reset, undo, preference validation
and font advances. The hosted settings adapter avoids native syscalls.
They do not simulate a reboot. To repeat from the repository root:

```sh
host=x86_64-unknown-linux-gnu
cargo check -p sunlight-ui
cargo test -p sunlight-edit --target "$host"
cargo test -p sunlight-ui --lib --target "$host" --features app,rich-label,svg,editor-syntax,wayland-keyboard
cargo run -p sunlight-ui --target "$host" --example two_editors
cargo test -p sunlight-edit --target "$host" --release --bin sunlight-edit -- syntax_sample --ignored --nocapture --test-threads=1
```

The release sample loads a string, measures first viewport preparation,
warms the full 900 × 640 view, then types and backspaces 50 times each
at the start, preparing syntax and drawing a framebuffer after every event.
It asserts unchanged final bytes. Source rows are 63 ASCII bytes and LF.
The 256 KiB exception is one unbroken line. The first preparation excludes
file load. Incremental timing excludes dispatch and draw. Frame timing
includes both, with an extra cached provider lookup in view. CPU is thread
runtime from Linux schedstat for the 100 iterations. Private KiB sums the
process smaps_rollup Private fields, including retained allocations, source
and framebuffer. Samples run sequentially in one process. Differences
between rows are not isolated allocation costs. Cache bytes count retained
lexer state and token vector capacities, excluding map nodes, temporary
spans and installed decorations. The 12 static schemes occupy 1,248 bytes.
There is no dynamic grammar cache. These measurements exclude compositor
and input transport. They are individual observations, not deadlines.

| Bytes | Syntax | Initial µs | Edit µs | Update µs | Frame p50 / p95 ms | CPU ms per 100 | Private KiB | Cache B |
| ---: | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1024 | off | 0.95 | 0.85 | 0.06 | 0.82 / 0.84 | 80.8 | 4460 | 0 |
| 1024 | Rust | 25.91 | 3.85 | 7.68 | 1.37 / 2.53 | 172.0 | 4508 | 4224 |
| 102400 | off | 0.40 | 1.09 | 0.07 | 1.14 / 1.76 | 125.7 | 4860 | 0 |
| 102400 | Rust | 30.08 | 1.25 | 4.68 | 1.84 / 1.88 | 184.5 | 4988 | 6272 |
| 1048576 | off | 0.46 | 0.89 | 0.06 | 1.14 / 1.15 | 113.7 | 8340 | 0 |
| 1048576 | Rust | 29.13 | 1.07 | 4.45 | 1.84 / 1.85 | 183.6 | 8588 | 6272 |
| 10485760 | off | 0.65 | 0.94 | 0.06 | 1.13 / 1.15 | 113.8 | 42900 | 0 |
| 10485760 | Rust | 30.96 | 1.02 | 4.34 | 1.84 / 1.85 | 183.6 | 44652 | 6272 |
| 262144 | off | 0.70 | 96.66 | 0.06 | 0.44 / 0.45 | 43.9 | 17416 | 0 |
| 262144 | fallback | 0.61 | 88.90 | 0.19 | 0.44 / 0.45 | 43.9 | 17416 | 0 |

Edit and update columns are medians. An earlier unoptimized single-line
sample took 108.6 ms per plain frame and 117.2 ms with fallback. Clipping
dropped both below 0.5 ms in this run. Different host load and allocator
history limit direct comparisons. Large files in this sample show only
the first viewport, without a scroll to the end or full-file parse.

## Disposable native qualification

Full Alpha SSH build from clean source 4a31a69a7, generation 70 on the
existing isolated KVM guest at /tmp/sunlight-devvm03-isolated. The manager
required 2 GiB free scratch. For the separate deploy step the staged ELF,
resources and offline home-partition-check.raw were temporarily held in
private host storage. All three SHA-256 checks passed on restoration.
The installed disk stayed in place. Expected, installed and running
payload IDs matched on both boots. SSH verified after desktop login both
times. The independently built editor matched base, selected and live
digests. The packaged ELF grew from 2,392,712 to 2,486,920 bytes, an
increase of 94,208 bytes (3.94%). This includes the menu and settings
changes. Both the isolated guest and the untouched generation 60 canonical
guest were confirmed stopped afterward.

### Observations and HIG checklist

* **Identity and window PARTIAL.** Run opened the existing CSD application.
  The two-document launch reached visible in 80 ms (trace 84720). The
  first frame can precede file load. Window title, controls, document
  icons, tabs and sidebar remained in place. No new launcher, icon,
  maximize, drag, file-association matrix or fullscreen qualification.
* **Appearance and layout PASS at 1280 × 720, scale 1.** QMP scene
  captures show [Sunlight Dark](sunedit-syntax-01/rust.png),
  [Sunlight Light](sunedit-syntax-01/light.png),
  [Latte preview](sunedit-syntax-01/preview.png),
  [Latte applied](sunedit-syntax-01/python.png),
  [Dracula](sunedit-syntax-01/dracula.png) and
  [Tokyo Night with light chrome](sunedit-syntax-01/tokyo.png).
  No comprehensive contrast audit. **Small displays PARTIAL** from hosted
  shrink/grow, narrow menus and zero-size regressions only.
* **Interaction PASS for sampled actions.** Clicked the
  [status picker](sunedit-syntax-01/language.png), exercised View by
  keyboard, changed tabs, copied and pasted into a scratch tab, typed an
  unterminated comment and a burst of characters, undid changes and
  discarded the scratch document through Ctrl+W. An early rapid series
  of pointer clicks did not advance reliably and some Enter presses
  inserted blank lines in that scratch tab. The final mode sweep used
  F10 and arrows with time to settle on each selection. The
  [mode comparison](sunedit-syntax-01/modes.png) pairs native status and
  source crops from 18 scenes of the same mixed fixture, one per mode.
  [Extensionless Python](sunedit-syntax-01/shebang.png) followed env python3.
  The full-window PNGs are lossless QMP captures.
* **Authority and persistence PASS for exercised paths.** The desktop
  session could not open the SSH user's Home paths. Used guest /tmp
  copies for the desktop and left permissions intact. Appended a space
  and x to a Persian comment, undid and redid x, saved and
  [searched](sunedit-syntax-01/search.png). SSH cat and wc confirmed
  the saved text, 250 bytes and ten LF bytes. A second process reopened
  it. After a cold reboot /tmp had cleared. Restored test inputs there
  from Home before reopening. [The reboot capture](sunedit-syntax-01/reboot.png)
  shows Dracula, highlighting off and C++ on prism.rs. Reset defaults
  restored automatic Rust and highlighting. Guest cmp returned zero
  after re-saving the saved Rust, Python and 18-mode fixtures. No
  cross-account settings or storage failure injection. Test fixtures
  remain in the isolated user's Home.
* **Lifecycle PASS for ordinary closes. Resources PARTIAL.** Two live
  instances (81 and 89) had matching digests. Guest Top showed 2.9 MiB
  private and below 0.1% CPU for PID 81 while idle. Display detached
  the final windows and the scheduler reaped all seven editor processes.
  The loader reported no remaining instances. This does not establish
  leak freedom or temporary-file cleanup. There is no syntax worker to
  join. No native per-frame CPU trace or native synthetic stale completion.
* **Hosted checks PASS** as detailed above. Large-file results describe
  the hosted model. Native testing covers ordinary documents, reboot,
  desktop behavior and resource settlement.
