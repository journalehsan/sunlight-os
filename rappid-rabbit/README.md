# Rappid Rabbit development

Run from the workspace root. On x86-64 Arch Linux with a running Hyprland
session, install the build tools, Wayland and XKB. Python is for the local
test only. Skip rustup installation if you already manage Rust with rustup.

```sh
sudo pacman -S --needed base-devel rustup wayland libxkbcommon python
rustup toolchain install nightly
cargo build --locked -p rappid-rabbit --bin rappid-rabbit --target x86_64-unknown-linux-gnu
env -u DISPLAY target/x86_64-unknown-linux-gnu/debug/rappid-rabbit
```

The explicit target overrides the workspace's freestanding default. Linux
selects Sunlight UI's Wayland runner with XKB and sunlight-fetch's host
transport. No X11 fallback is provided. Keep the session's XDG_RUNTIME_DIR
and WAYLAND_DISPLAY. The two internal start assets are embedded on Linux;
the SunlightOS account broker and persistent shield preferences are unavailable.

For a one-command host build and launch, run this from the workspace root:

```sh
tools/run_rappid_rabbit.sh
tools/run_rappid_rabbit.sh --release https://example.com
```

The helper uses the debug binary by default, builds it when missing, preserves
Wayland session variables, removes `DISPLAY`, and forwards remaining arguments
to Rabbit. Use `--build` to force a rebuild or `--trace` to enable Wayland and
document tracing.

## Local smoke test

In a separate terminal, serve only these two files:

```sh
mkdir -p target/rr-local
printf '%s\n' '<!doctype html><title>Local Rabbit</title><h1>Local Rabbit</h1><a href="/next.html">Open second page</a>' >target/rr-local/index.html
printf '%s\n' '<!doctype html><title>Second page</title><h1>Local link worked</h1><p>Resize this window.</p>' >target/rr-local/next.html
python3 -m http.server 8765 --bind 127.0.0.1 --directory target/rr-local
```

Launch with tracing for this test:

```sh
env -u DISPLAY WAYLAND_DEBUG=1 target/x86_64-unknown-linux-gnu/debug/rappid-rabbit 2>target/rr-live.log
echo "$?"
```

Check `hyprctl clients` for Rappid Rabbit with XWayland disabled. Click the
address field, press Ctrl+A, type `http://localhost:8765/` and press Enter.
Wait without moving the mouse. Click **Open second page** and check for
**Local link worked** and two HTTP 200s. Resize the window and check the
new layout. Close via the compositor; expect exit 0. The log should show
xdg configure, keyboard and pointer events, surface commits, reflow and
xdg close/destruction. Stop the server with Ctrl+C.

## Search regression on Wayland

From the workspace root, run the host build and serve the unstyled fixture:

```sh
cargo build --locked -p rappid-rabbit --bin rappid-rabbit --target x86_64-unknown-linux-gnu
python3 -m http.server 8765 --bind 127.0.0.1 --directory rappid-rabbit/tests/search
```

In a second terminal, close each window before starting the next:

```sh
rabbit=target/x86_64-unknown-linux-gnu/debug/rappid-rabbit
env -u DISPLAY WAYLAND_DEBUG=1 "$rabbit" http://localhost:8765/ 2>target/rr-local.log
env -u DISPLAY WAYLAND_DEBUG=1 "$rabbit" 'https://www.google.com/search?q=rust+wayland' 2>target/rr-direct.log
env -u DISPLAY WAYLAND_DEBUG=1 "$rabbit" https://www.google.com/ 2>target/rr-home.log
```

On the fixture, check the text, blue link and controls against a white page
below the dark toolbar. Focus the input, press End, append `rust` to the
prefilled `café & ` and press Enter. After reload, repeat with Submit.
Both server log entries must show `GET /?q=caf%C3%A9+%26+rust HTTP/1.1`
and status 200. The fixture contains no script.

On Google, compare direct navigation with typing `rust wayland` on the
homepage and pressing Enter. Use the toolbar's developer tools button for
HTTP status and scene counts. Only count success if several titles are
readable and a result opens.

On December 26, 2026, Hyprland reported native Wayland (xwayland=false).
Initially both requests failed before parsing with “peer closed connection
without sending TLS close_notify”. The full-body reader waited for EOF
after complete chunk framing. With framing fixed, the homepage returned
200 with an editable input. Direct search kept the supplied URL. The form
navigated to the following URL (the per-request signature is redacted):

```text
https://www.google.com/search?ie=ISO-8859-1&hl=en-IR&source=hp&biw=&bih=&q=rust+wayland&iflsig=<redacted>&gbv=1
```

Both searches returned 200 and a 37-node document. Initially the scene
contained no text or links: the inline formatter skipped a block inside
the noscript wrapper. After layout correction, both showed “Please click
here if you are not redirected within a few seconds.” The single link was
a fallback, not a result. A separate HTTP check with the fetch user agent
showed a noscript link to `/httpservice/retry/enablejs`. The ordinary
browser build does not execute page scripts. No CAPTCHA or consent screen
appeared.

### Manual fallback and automatic refresh (December 26, 2026)

Before the refresh change, direct search stayed on the fallback for over
one minute. One click on **here** navigated to
`https://www.google.com/httpservice/retry/enablejs?sei=<per-request value>`.
The address bar settled on that destination (HTTP 200, “Turn on JavaScript
to keep searching”). The fallback did not repeat. The links were browser
help, not results. The homepage submission also stalled before the change.

To inspect the response and final URL on native Wayland, run each command
separately after the host build. On the homepage, enter `rust wayland` and
press Enter. The traces include raw responses and request-specific values;
keep them local.

```sh
rabbit=target/x86_64-unknown-linux-gnu/debug/rappid-rabbit
env -u DISPLAY WAYLAND_DEBUG=1 "$rabbit" --trace-document 'https://www.google.com/search?q=rust+wayland' >target/rr-direct-after.log 2>&1
env -u DISPLAY WAYLAND_DEBUG=1 "$rabbit" --trace-document https://www.google.com/ >target/rr-home-after.log 2>&1
```

The search response contained a zero-delay HTML refresh inside `noscript`
with the same destination as the link. Rabbit now follows one immediate,
same-origin refresh from a successful HTML document through normal navigation.
The follow-up also checks the origin on HTTP redirects. Delayed refreshes,
self-reloads, documents with a base URL override and further refreshes are
unsupported. Both searches automatically reached JavaScript help on Wayland
without a fallback click. Neither rendered result titles or a result to open.

### Trusted Release Viewer

Run these in separate terminals from the workspace root:

```sh
python3 rappid-rabbit/fixtures/releases.py --delay 5
cargo run --locked -p rappid-rabbit --features js-dom-fixture --target x86_64-unknown-linux-gnu -- --release-fixture
```

Only the explicit launch runs the compiled HTML and JS fixture. Its origin
is http://127.0.0.1:8765/ and its one outstanding GET is restricted to
`/api/releases`, including redirect checks. The shared sunlight-fetch worker
returns at most 64 KiB. Rabbit parses JSON as data and the viewer shows
the three sample releases. Ordinary navigation to the same server leaves
the button inert.

Click Load releases to see loading and then the list. Repeat and click
Leave viewer during loading: the window replaces the document and drops
its session and receiver. The worker can finish without updating the new
document. Restart the server with `--missing` for HTTP 404 or stop it
for connection refusal. Reopen the fixture after leaving.

### Trusted Task List

```sh
cargo run --locked -p rappid-rabbit --features js-dom-fixture --target x86_64-unknown-linux-gnu -- --task-fixture
```

Add a title using Enter or Add, mark tasks complete with their checkboxes,
and remove them with Delete. The count shows incomplete tasks. Titles use
plain text, and the list resets when the window closes. This fixture needs
no server. Only the explicit launch runs its compiled script; opening
`fixtures/tasks.html` through ordinary navigation leaves the script inert.

To check row identity, enter the same title twice, first with Enter and
then with Add. Check only the second row and delete the first. The checked
row should remain with `0 remaining`. Add `<b>x</b>` and verify that the
angle brackets are visible and the new checkbox and Delete button work.
Submitting only spaces should leave the list and count unchanged.

### Inline script control

Stop the search fixture server, then serve the existing trusted fixture:

```sh
python3 -m http.server 8765 --bind 127.0.0.1 --directory rappid-rabbit/tests/fixtures
```

In another terminal, close Rabbit before running the harness:

```sh
env -u DISPLAY WAYLAND_DEBUG=1 target/x86_64-unknown-linux-gnu/debug/rappid-rabbit http://localhost:8765/js_dom_smoke.html >target/rr-inline.log 2>&1
cargo run --locked -p rappid-rabbit --features js-dom-fixture --example js_dom_smoke --target x86_64-unknown-linux-gnu
cargo test --locked -p rappid-rabbit --features js-dom-fixture --test js_dom_fixture --target x86_64-unknown-linux-gnu
```

Ordinary navigation displayed `Old`. The explicit harness ran the compiled-in
inline script and painted `New Text` (see `target/js-dom-smoke/`). The default
build omits SunJS. Even with `js-dom-fixture`, navigation never schedules
inline scripts or fetches discovered script sources. Only trusted callers
install the fixture DOM bindings and invoke the engine. The first missing
prerequisite for remote scripts is an isolated execution context with enforced
origin and script admission policy for each document. The fixture's work
limits do not provide that boundary. See the
[DOM adapter contract](../docs/libc/javascript.md#controlled-golden-fish-dom-adapter).

Run the shared regressions and build the SunlightOS release application:

```sh
cargo test --locked -p sunlight-fetch --features host-linux --lib --target x86_64-unknown-linux-gnu
cargo test --locked -p rappid-rabbit -p sunlight-ui --target x86_64-unknown-linux-gnu
bash tools/build_rappid_rabbit.sh
```

## SunlightOS

```sh
bash tools/build_rappid_rabbit.sh
```

This uses the native std overlay, Display window and capability IPC fetch
backend. Building the release binary does not deploy or boot a guest.

## Independent document-engine qualification

Use [golden-fish-test](../tools/golden-fish-test/README.md) to inspect the
actual DOM, computed styles, layout and pixels without opening Rabbit.
[GF-HARNESS-01](../docs/browser/GF-HARNESS-01.md) records the qualification
and lists the browser behaviors that still need integrated testing.

## Security foundation

## RR-UI-03 browser controls

The toolbar hamburger opens the trusted Rapid Rabbit application menu. Ctrl+F
opens the native find bar; Enter and Shift+Enter move between visible retained
text matches and Escape closes it. Ctrl+Plus, Ctrl+Minus, and Ctrl+0 update the
tab-local zoom setting exposed by the menu. Genuine Golden Fish page scaling is
deferred until the engine publishes a layout-aware scale contract. A pending
navigation paints a restrained amber indeterminate segment inside the address
field and removes it when the existing navigation settles, fails, or stops.

See [RR-UI-03](../docs/browser/RR-UI-03.md) and its machine-readable results
ledger for qualification boundaries.

`RR-SECURITY-01` is the required boundary before expanding ordinary page
JavaScript, DOM integration, networking or persistent storage. The policy
contracts, conservative unsupported behavior, fixtures and maturity matrix are
documented in [RR-SECURITY-01](../docs/browser/RR-SECURITY-01.md). General
untrusted web browsing remains blocked until response authorization is wired
through every execution path and a brokered renderer/process isolation
milestone is qualified.
