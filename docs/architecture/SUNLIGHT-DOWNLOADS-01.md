# SUNLIGHT-DOWNLOADS-01

**PARTIAL · Hosted preview · 2026-12-27**  
[Results](SUNLIGHT-DOWNLOADS-01-results.json) · [Dark, active](sunlight-downloads/active.png) · [Light, completed](sunlight-downloads/completed.png) · [Compact](sunlight-downloads/compact.png)

## Run on Manjaro or Arch

Use a Wayland session with the repository Rust toolchain, a C toolchain,
pkg-config, Wayland and libxkbcommon. Optional host tools are wl-clipboard
for paste, libnotify for notifications and xdg-utils for opening folders.
Run from the repository root as the desktop user. The app is a separate
Cargo workspace so the native system image and root package set stay unchanged.

```sh
./tools/downloads.sh
./tools/downloads.sh --light
```

For a controlled trial, run the following in a second terminal. The server
binds only loopback. Stop it with Ctrl+C after the trial.

```sh
cargo run --manifest-path sunlight-downloads/Cargo.toml --release \
  --target x86_64-unknown-linux-gnu --example fixture
```

Add `http://127.0.0.1:18761/Ocean-survey.bin` and leave the filename and
folder blank for the defaults. The payload is 16,777,247 bytes and the
expected SHA-256 is `13078bb1c28ccf565b265c38683567b596e26dab16913353e95db703cf27d504`.
Try `small-index.txt`, `plain.bin` or `unknown.bin` on the same origin.
The last two use a single response. The example throttles every stream by
30 ms per 8 KiB. It generates bytes on demand. No external files are needed.

For the Rabbit preview build Downloads first. If CARGO_TARGET_DIR is set,
adjust the executable path to match. Middle-click the link on the fixture
page, inspect the URL and confirm in Downloads. The environment variable
selects a trusted local binary. Never set it from page input.

```sh
export SUNLIGHT_DOWNLOADS_BIN="$PWD/sunlight-downloads/target/x86_64-unknown-linux-gnu/release/sunlight-downloads"
cargo run --locked --target x86_64-unknown-linux-gnu -p rappid-rabbit \
  --bin rappid-rabbit -- http://127.0.0.1:18761/
```

Use Ctrl+N to add, Tab to move through fields, Ctrl+V to paste, Ctrl+F to
search, J/K to select, Enter to toggle details or submit a form, and Esc
to dismiss. Click File to toggle alphabetical sorting. Right-click a row
for queue settings. The connection control cycles 4, 8 and 1 for new jobs.
The simultaneous job control cycles 2, 3 and 1. Move to front changes FIFO
order for a queued item. Pause all affects eligible jobs. Remove asks before
cancelling or removing history and never deletes published files. Ctrl+Q
closes the window. Scheduled is explicitly unavailable.

The developer CLI accepts a public URL on stdin with `--add`, lists
IDs, states and byte counts with `--list`, and changes the default with
`--cycle-connections`. Only use public URLs without sensitive path
components. The desktop entry and SVG are provided for manual installation
alongside the binary. The launcher does not install or register a service.

## Ownership and audit

| Area | Evidence and implementation decision |
| --- | --- |
| Fetch | `sunlight-fetch/src/downloader.rs` calls `PendingRequest::read_body` then writes a Vec. CLI chunk options and README language do not demonstrate segmented file transfer. The crate provides a library and CLI. No existing persistent download owner was found in the [service registry](../SunlightD/SUNLIGHTD_SERVICE_MANAGEMENT.md) or sunlightd load_units. |
| HTTP, TLS and execution | `sunlight-fetch/src/managed.rs` extends the library and reuses its IPC host transport, DNS, sunlight-http parser and serializer, rustls and webpki roots. The original CLI keeps its blocking transport defaults. Managed requests use 20 s connect and socket inactivity timeouts. DNS and total duration have no hard deadline. TLS debug logging is now opt-in via SUNLIGHT_FETCH_TLS_DEBUG. Native Fetch uses capability IPC and sunlight-tls. Its single-threaded deadline model cannot be assumed safe for host-style parallel workers. |
| Queue | `sunlight-downloads/src/host.rs` runs one on-demand same-user process with an exclusive file lock, a private Unix socket, Tokio timers and at most three blocking tasks. Each task delegates to Fetch with at most eight lanes. No new HTTP library or service discovery path. The process exits five seconds after clients and runnable work disappear. |
| UI | `src/ui.rs` uses Sunlight UI Canvas, Theme, UiSymbol, sun-font and client decorations. Sunlight UI Wayland handles drag, maximize, minimize and close. A bounded command channel and snapshot channel separate UI and socket I/O. Counts are global. The table follows the selected filter. Telemetry samples cumulative bytes every half second with at most 60 samples per job. The graph shows recorded samples, the range map shows progress within each partition, and the connection count tracks body readers. Unknown sizes and ETA use unavailable markers. |
| Rabbit | `rappid-rabbit/src/download_review.rs` checks the current rendered document generation, hit target, navigation state and exact origin. A physical middle-button event can open one review window. The only payload on stdin is a validated HTTP(S) URL. No cookie, authorization header, destination, generic script binding or ambient browser authority is transferred. A review is an untrusted proposal and needs local confirmation. No authenticated browser RPC, progress return channel or automatic interception is claimed. |
| Storage and session | The [State Storage SDK](sunlight-state-policy-01-sdk.md) requires an authenticated caller and documents the native adapter as unavailable. No caller identity is fabricated. Linux uses personal files under HOME. No native service state, privileged policy, installation map or VM was touched. No background work across logout is promised. |
| Desktop services | Hosted terminal outcomes invoke notify-send with generic text, no URL or filename. SUNLIGHT_DOWNLOADS_QUIET suppresses it. Folder opening uses xdg-open. Existing Files job widgets handle local file operations and do not own network downloads. The coordinator is an ordinary host process. Native notifications, Files grants, System Monitor diagnostics, SunBus indicators, shutdown settlement and a Service Manager unit remain unqualified. No native unit or registry assignment is made. |

## Integrity and recovery

The 64-record queue lives in a mode-0700 directory at
`~/.sunlight-downloads`. Its socket relies on Linux directory permissions.
Same-UID processes share authority. Queue snapshots include private URLs
and validators and are stored unencrypted. Only use trusted personal home
directories. Credentials, queries, fragments, redirects, encoded responses
and Transfer-Encoding including chunked are rejected. Close-delimited
responses cannot distinguish an early clean EOF from the real end without
an independent expected hash. HTTPS uses normal certificate verification.
An external HTTPS transfer was not qualified.

Fetch requests bytes 0–0. A normal 200 is consumed directly. A valid 206
with a strong ETag enables disjoint ranges. Weak or absent validators lead
to a fresh single stream. Each resumed request uses If-Range, exact 206,
ETag, Content-Range, total and length checks. Workers use positioned writes
and 32 KiB reads. A changed identity or invalid range fails the transfer.
There are two connection retries with two and four second delays. The
backoff clock is process-local. No bandwidth shaping or FastLane path is used.

The worker pins the Downloads directory or one existing direct child with
no symlink traversal. Only a safe leaf is accepted. A mode-0600 exclusive
partial lives beside the destination. After sync and hashing, an optional
expected SHA-256 must match. A no-clobber hard link publishes the complete
inode, followed by partial unlink and directory sync. If the destination
exists, choose a different name or cancel. Replace is unavailable. Filesystems
without hard links fail closed. No downloaded file is launched. The host
path assumes trusted same-UID applications and no adversarial concurrent
local mutation. No power-loss durability claim is made.

A pause drains workers before committing per-lane byte counts, size, ETag
and partial SHA-256. Resume re-probes the resource and checks the local
digest before writing. Queue changes use a synced temporary JSON file,
rename and directory sync. Unexpected process loss during active writes
leaves the partial in place and the job failed on reload. Automatic crash
reconstruction is unavailable. Inspect the partial before restarting with
a different name. A deliberate cancellation can remove partial data.
Closing the UI leaves the worker alive. Native builds expose an offline
window only until an authorized storage and session adapter is available.

## Qualification

```sh
cargo test --release --manifest-path sunlight-downloads/Cargo.toml --target x86_64-unknown-linux-gnu
cargo test --locked --target x86_64-unknown-linux-gnu -p sunlight-fetch
cargo test --locked --target x86_64-unknown-linux-gnu -p rappid-rabbit --bin rappid-rabbit
bash tools/build_native_std.sh check --manifest-path sunlight-downloads/Cargo.toml
```

The app tests exercise real loopback transport and byte comparisons,
short response retry, pause, reload, cancellation, changed identity,
tampering, incorrect ranges, /dev/full, wrong checksum, unsafe names,
symlink escape and publication collision. The review test renders the form
at three sizes and checks that submission requires an explicit action.
Rabbit's binary test loads an HTTP page, hits its rendered links and checks
cross-origin, file, query and stale-generation denial. No DOM, script,
style or layout engine changes were made. Full browser-to-manager runtime
and notification delivery are outstanding. Host screenshots are real
Wayland captures. Native runtime is NOT_RUN by instruction.

The host supplied Manjaro 27.2 Caldonia via lsb-release and manjaro-release,
an Arch marker, and Ubuntu 24.04 via os-release. Measurements are from
this mixed environment with Hyprland 0.57.2, not a clean Arch installation.
The build used temporary Cargo target directories due to workspace write
errors. See the JSON for measurements and qualification limits.

The `review_to_background_worker` regression uses the real Sunlight UI
event path and Unix socket with a generated loopback payload. It selects
an existing Reports subfolder, filters active jobs, pauses and resumes the
transfer, drops the UI, checks every published byte and waits for worker
exit. The six Downloads release tests passed. The combined Fetch and
Rabbit host run passed 331 tests with `cargo test --locked --target
x86_64-unknown-linux-gnu -p sunlight-fetch -p rappid-rabbit --lib --bins
--tests`. Captures and performance samples precede the optional checksum
field and final socket polling cleanup. Final checks included the launcher
with `--list`, the release tests and the native UI compile check.

The one-lane run took 62.22 s. Four lanes took 15.76 s. Both produced the
same digest. Each lane had its own artificial delay, so this measures
concurrency under a controlled constraint. The worker used 3,964 and 4,104
KiB RSS in the two headless samples. Neither a per-connection allocation
cost nor a real-world speedup can be inferred from these two process samples.
No FastLane path is enabled. Any future integration requires independent
authorization, accounting, cancellation and integrity tests.
