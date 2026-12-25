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

To build the native Sunlight example with the existing std overlay:

```sh
bash tools/build_native_std.sh build --locked -p solar-basic --features gui-demo --example click-form
```

The example is not in the guest installation manifest or independent app
deployment list. A guest smoke requires making the built ELF executable
in a Sunlight desktop session, launching it there and checking the label,
keyboard activation, resize and orderly close. Hosted tests and a native
ELF build do not qualify that path.
