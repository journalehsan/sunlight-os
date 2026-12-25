# Solar BASIC host slice

From the repository root on x86-64 Linux:

```sh
cargo build --locked -p solar-basic --target x86_64-unknown-linux-gnu
cargo test --locked -p solar-basic --target x86_64-unknown-linux-gnu
target/x86_64-unknown-linux-gnu/debug/solar-basic run solar-basic/examples/expression.bas
```

The example prints `42`. Use the explicit Linux target because the repository
defaults to the freestanding `x86_64-unknown-none` target. Successful runs exit
with status 0, file or execution errors exit with status 1, and invalid CLI
arguments exit with status 2. BASIC syntax and runtime diagnostics are written
to stderr as `file:line:column: kind: message`. Lines and columns start at 1.
Columns count Unicode scalar values, with each tab and combining mark
counting as one column, regardless of UTF-8 byte length or display width.

The supported program is UTF-8 with one `PRINT expression` per line (blank
lines are allowed). `PRINT` is a new case insensitive standalone statement
for the output role that SBSP gives to `{%| expression %}`. The CLI writes each
result followed by a newline. Expressions support decimal integers, unary
`+` and `-`, parentheses, arithmetic `+ - * / %`, and one comparison
(`== != < > <= >=`) per expression level. Comparisons return `True` or `False`;
their operands, like arithmetic operands, must be integers. Variables,
strings, control flow, calls, and program-defined exit statuses are outside
this slice.

The expression code adapts the operator scanner, 64-token budget, recursive
descent precedence levels, left-associative arithmetic, saturating decimal
accumulation and binary arithmetic, and operator and zero-divisor error
messages from [SBSP math.rs](../services/solar/src/sbsp/math.rs). It adapts
integer and Boolean output formatting from
[SBSP value.rs](../services/solar/src/sbsp/value.rs). It rejects token overflow
and trailing tokens explicitly, and handles the signed edge cases of unary
minus and remainder without panicking.

The SBSP math module cannot be imported as-is: it evaluates while parsing,
imports `SbspContext`, `ShmPagePool`, and the KV native dispatcher, and has
inconsistent comparison return types and a stray block after variable
lookup. Its value enum also embeds a recursively sized inline array.
The template lexer treats text outside tags as HTML and the executor emits
HTML-escaped output. The SBSP error strings carry no locations. The standalone
core therefore parses the whole file into an AST before executing it and
uses half-open UTF-8 byte spans in tokens, expressions, statements, and
diagnostics.

Execution lowers that AST to private, in-memory stack instructions. The VM
keeps source spans on instructions that can fail: the operand for an integer
type check, the operator for arithmetic errors, and the statement for output
errors. It checks the left operand before executing the right operand, matching
the reference evaluator's error order. `PRINT` writes to a caller-supplied
stream; the CLI supplies stdout and resolves diagnostic spans against the
original source. The core has no dependency on the CLI or the Solar service.
The AST evaluator is compiled into tests for comparison with the VM.

## Form Designer (Linux / Wayland)

From the repository root in a Wayland session with libxkbcommon installed:

```sh
cargo run --locked -p solar-basic --target x86_64-unknown-linux-gnu --features form-designer --example form-designer
cargo test --locked -p solar-basic --target x86_64-unknown-linux-gnu --features form-designer --example form-designer
```

The designer starts with click-form. Append `-- path/to/form.xml` to the run
command for another project. Click **File**'s path field to replace it, then
choose **Open** or **Save**. Saving the bundled sample prompts for a copy.
Use a separate directory per project: Save writes all three files there.
Repeat Save to confirm replacement. Files are staged individually; an
interruption during replacement can leave a mix of generations.

Select a control, drag to move or drag its orange corner to resize. Toggle
8 px snapping in the toolbar. Click an inspector field to replace its value;
Enter commits, Tab advances and Esc cancels. **Preview** (F5) runs a copy
through the existing BASIC handlers. Click Calculate to see 42. Stop preview
to return to the design. New, Open and Quit ask before discarding edits.

Adding a Button creates a Click binding and a SUB that sets the first label
to 0, adding a label if needed. Set on_click to an existing SUB to reuse it,
to a new name to append a stub, or clear it to unbind. TextBox uses Sunlight
UI's TextInput; typing in Preview is temporary and has no BASIC binding.

An untouched sample saves byte-for-byte. The demo embeds its three files
at build time and accepts exactly one button followed by one label. It
ignores designer geometry (`<?solar-layout x y w h?>` before a moved or
resized widget) and uses its fixed column. Extra controls and multiple
bindings run in the designer preview only.

Wayland smoke: Hyprland, 1080 x 620, scale 1, dark theme. Local captures in
`target/solar-designer/`: `loaded.png`, `edited.png`, `preview.png` and
`reopened.png`. Use at least 800 x 520. Native designer, light theme and
smaller window sizes were not qualified.

## Click form demo

The optional `click-form` example uses Sunlight UI's `App`, `Column`,
`Button` and `Label`. [form.xml](examples/click-form/form.xml) declares the
window and its two widgets. [bindings.txt](examples/click-form/bindings.txt)
opts the `compute` button's `Click` event into the `ShowResult` handler.
Leaving the binding file empty leaves the button unbound. Widget IDs are case
sensitive; BASIC keywords and handler names are case insensitive.

[handlers.bas](examples/click-form/handlers.bas) uses the separate handler
parser. Its only new syntax is `SUB name`, one `SETLABEL widget_id, expression`,
and `END SUB`. Each handler is invoked by name from the host. The existing VM
evaluates the expression and sends its formatted value and target ID through
`LabelHost`. The demo verifies that the ID names its label before changing
the text. Click **Calculate** to change **Ready** to **42**. The regular
`solar-basic run` command continues to accept only the existing PRINT syntax.

Run the headless example tests on Linux:

```sh
cargo test --locked -p solar-basic --features gui-demo --example click-form --target x86_64-unknown-linux-gnu
```

The test paints into an in-memory Sunlight UI canvas, dispatches a click
through the same app and binding code, and checks the ID and label text.
It also exercises missing button, label and handler diagnostics. It does
not connect to a display.

From a Linux Wayland session, run:

```sh
cargo run --locked -p solar-basic --features gui-demo --example click-form --target x86_64-unknown-linux-gnu
```

Move the pointer over **Calculate**, click, and verify that the result shows
**42**. Close the window through the compositor and check that the command
exits normally. Hyprland may tile the window; the button and label stay near
the upper left corner.

The Linux entry point uses [`sunlight_ui::wayland::run`](../sunlight-ui/wayland.rs).
It acknowledges xdg-shell configure events before presenting an opaque
`wl_shm` buffer, delivers compositor input through `App::update`, and
repaints through `App::view` when an update requests it. Pointer motion
updates the focused surface's local coordinates; a matched left release
delivers `Event::Click`. The compositor owns the outer window and sends the
close request through `App::close_requested`. The Linux adapter covers
pointer movement and buttons; keyboard input, app timers, and native desktop
extensions are outside its current scope.

On SunlightOS, [`Window::run_with`](../sunlight-ui/app.rs) still polls Display
through `poll_event_timeout` and commits the frame when `App::update` or a
window callback requests a redraw. The separate
[Helios C probe](../tools/tests/helios-libwayland-client.c) has useful
configure, shared-memory, and buffer-release examples, but its
`pointer_button` checks for serials 2 and 3, and `pointer_motion` calls
`pointer_leave`. Its [Rust renderer](../sunlight-ui-wayland/src/lib.rs)
exports fixed-size paint and hit-test functions. The probe and guest bridge
remain unchanged. The previous Linux entry point rejected the platform before
connecting, independently of those probe-specific input assumptions.

On Hyprland 0.57.2, the window mapped and a compositor capture showed **42**
after a pointer move and click. The Wayland trace recorded enter serial
36987, in-surface motion, press/release serials 36992/36993, a new buffer
commit, and an xdg-toplevel close followed by orderly destruction. The
command exited with status 0. Local evidence is in
`target/solar-basic-wayland/live.log` and
`target/solar-basic-wayland/after-first-click.png`. This is a Linux smoke
test at scale 1; keyboard, multiple themes, and other display scales were
outside the live check.

### Native Sunlight desktop

To link the example alone with the existing native std overlay:

```sh
bash tools/build_native_std.sh build --locked --release -p solar-basic --features gui-demo --example click-form
```

For an [installed development VM](../docs/architecture/sunlight-devvm-01.md),
run these commands from the repository root. The first step also builds the
example. Use the full guest update because `click-form` is outside the
independent application list.

```sh
SUNLIGHT_CLICK_FORM=1 ./tools/vm/dev.sh build
./tools/vm/dev.sh stop
./tools/vm/dev.sh deploy
./tools/vm/dev.sh start --headless
./tools/vm/dev.sh verify
./tools/vm/dev.sh version
./tools/vm/dev.sh info
```

Sign in to the graphical desktop, press **Super+R**, enter
`/usr/bin/click-form` and press **Enter**. Check for **Solar BASIC** and
**Ready**, move the pointer onto **Calculate**, then left-click. Check for
**42** and close the focused window with **Alt+F4**.

The [release script](../tools/alpha-release.sh) opts the development build
into the same mechanism as Widget Gallery: a root-owned executable
[RAMFS marker](../sunlight-fs/src/ramfs.rs) and an exact
[embedded ELF mapping](../kernel/src/process/spawn.rs). Desktop Run uses
`sun_exec` to launch it. The [example](examples/click-form/main.rs) embeds the
same three files with `include_str!` on both platforms. On Sunlight,
`Window::connect` and `Window::run` enter the native `run_with` loop.
An ordinary build omits both the marker and the ELF.

**Guest smoke, December 25, 2026.** The existing KVM development VM booted
the installed Alpha SSH build `0.3.11481-alpha.3` (revision `c12aa5c25`
plus the local packaging changes), generation 33, VirtIO 1280×720.

| Check | Result |
| --- | --- |
| Native link | PASS. The 152,224-byte static ELF matched the bytes in the staged kernel at offset 32,331,512. SHA-256: `9ca80d2b3bd0a441751ca5415563c852c32eb7d27dc6ed2d226a64efd4a28c66`. |
| Installation | PASS. The SUNRES01 inventory contained `/usr/bin/click-form`. Expected, installed and running kernel and resource hashes matched for build `acf9688a2720bd3926e05c631d203966b8594958e8075dea62eb3785a115e7cd`. |
| Live desktop | PASS. Run launched PID 49, window 3. **Ready** remained visible with the pointer over **Calculate**. One left press and release changed it to **42**. |
| Close | PASS. Alt+F4 detached window 3 with zero remaining. PID 49 exited with code 0, was reaped, and Display removed the app instance. |
| Linux regressions | PASS. Nine library, CLI and core tests, three headless demo tests, and the CLI example (printed `42`, exit 0). |

Local evidence under `target/solar-basic-sunlight/`: `ready.png`,
`before-click.png`, `after-click.png`, `closed.png`, `qmp-actions.jsonl`,
`serial.log` (filtered), `build.log`, `verify.log`, `version.json` and
`info.json`. Captures used the VirtIO device `scene`. The pointer started
at the center of the desktop; check its position before clicking if replaying
these relative movements. Keyboard activation and resize were not tested.

```sh
# From the signed-in desktop, with the demo closed:
python3 -B tools/empires_m3_qmp.py vm/dev/qmp.sock key meta_l r
# Wait for the Run input field.
python3 -B tools/empires_m3_qmp.py vm/dev/qmp.sock type /usr/bin/click-form
python3 -B tools/empires_m3_qmp.py vm/dev/qmp.sock key ret
# Wait for Ready.
python3 -B tools/empires_m3_qmp.py vm/dev/qmp.sock move 0 -80
python3 -B tools/empires_m3_qmp.py vm/dev/qmp.sock move 0 -80 4
python3 -B tools/voice_recorder_qmp.py vm/dev/qmp.sock shot "$PWD/before-click.png" scene
python3 -B tools/empires_m3_qmp.py vm/dev/qmp.sock click left
# Wait for 42.
python3 -B tools/voice_recorder_qmp.py vm/dev/qmp.sock shot "$PWD/after-click.png" scene
python3 -B tools/empires_m3_qmp.py vm/dev/qmp.sock key alt f4
```
