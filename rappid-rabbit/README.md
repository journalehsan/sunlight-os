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

## SunlightOS

```sh
bash tools/build_rappid_rabbit.sh
```

This uses the native std overlay, Display window and capability IPC fetch
backend. Building the release binary does not deploy or boot a guest.
