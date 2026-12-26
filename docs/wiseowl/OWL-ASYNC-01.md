# OWL-ASYNC-01 — Unified Tokio Runtime Audit

## Result

Wise Owl now has one shared runtime policy in `wiseowl-runtime`. The policy is
Tokio **1.55.0**, the same qualified line used by the native SSH/Tokio probes.
Linux uses Tokio's multi-thread scheduler with native I/O drivers. SunlightOS
selects the existing owner-task current-thread model and the vendored Tokio,
Mio, and socket2 integration already qualified by `tools/ssh-runtime` and
`tools/tokio-tcp`.

The Linux `wiseowl-braind` host daemon now uses Tokio Unix Domain Sockets,
async framed reads/writes, local task spawning, SO_PEERCRED, and the shared
runtime shutdown path. Existing native Wise Owl daemons retain their native
IPC entrypoints and message semantics.

## Toolchain and std

The active toolchain is `rustc 1.98.0-nightly (8954863c8 2026-06-05)` and
`cargo 1.98.0-nightly (0b1123a48 2026-06-01)`, selected by `rust-toolchain.toml`.
The workspace default remains `x86_64-unknown-none` for kernel builds. Native
std applications use `tools/build_native_std.sh` with the prepared
`x86_64-sunlightos` target and `-Z build-std=std,panic_abort`. The existing
Python, SSH, and Hayro paths already use this native std overlay; no compiler
upgrade was needed.

Wise Owl libraries still retain `no_std` feature paths for the legacy/native
IPC bodies. This audit does not remove those compatibility paths or silently
replace native IPC with Unix sockets.

## Cross-project comparison

| Area | Rapid Rabbit | SunlightOS native runtime | Wise Owl after this change |
| --- | --- | --- | --- |
| Tokio | 1.55.0 through workspace patch | Vendored 1.55.0 | Shared 1.55.0 |
| I/O runtime | Several current-thread runtimes | Current-thread owner task | Current-thread on SunlightOS; multi-thread on Linux |
| I/O | `sunlight-fetch` integration | Tokio → socket2 → Mio → Ring 3 readiness | Tokio UDS for host Brain; native IPC preserved |
| timers/wakeup | Tokio time on current-thread runtime | Native readiness/wakeup and Tokio timers | `enable_all`, no periodic polling added |
| lifecycle | Explicit runtime shutdown paths | Runtime and I/O ownership stay on one task | One runtime per daemon process, bounded shutdown |

## Storage and IPC

The existing SQLite MTM store remains synchronous and mutex-owned. It is not
made async merely to change its spelling; a future migration should use
`spawn_blocking` around bounded SQLite transactions and define cancellation
ownership first. Native MemoryDB and Index IPC remain their existing native
message transports. Linux Brain's UDS path is now async and retains the shared
wire definitions and SO_PEERCRED authorization.

## Verification

- Host: `cargo check -p wiseowl-runtime -p wiseowl-brain --target x86_64-unknown-linux-gnu` passed.
- Host: `cargo test -p wiseowl-runtime --target x86_64-unknown-linux-gnu` passed (2 tests).
- Native: `bash tools/build_native_std.sh check -p wiseowl-runtime --release` passed.
- Native: release link of `wiseowl-runtime-probe` passed.
- Native execution: **BLOCKED/NOT PASS**. The disposable guest entered an
  unrelated scheduler panic at `kernel/src/sched/eevdf.rs:30` (`divide by
  zero`, LAPIC tick event) before the probe ran. The installed VM was running
  generation 45, but its SSH identity did not authorize the attempted session;
  no deployment or reinstall was performed.

No performance numbers are claimed here. Runtime initialization, task
creation, CPU, memory, IPC latency, and shutdown measurements remain a
separate qualification milestone after the guest scheduler fault is fixed.

## Next milestone

Migrate the Linux MemoryDB, Index, and Memory daemons to the same Tokio UDS
accept/task pattern, then add matched native guest probes for Wise Owl's real
IPC services. Keep SQLite synchronous until a measured blocking profile shows
that `spawn_blocking` improves service latency without weakening transaction
or cancellation guarantees.
