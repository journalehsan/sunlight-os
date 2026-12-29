# SUNINPUT-02 — graphical keyboard settings and desktop integration

**Partial native qualification under [SUNBUS-01](../sunbus/SUNBUS-01.md).** This work builds on the
SUNINPUT-01 implementation documented in [SUNINPUT-01](SUNINPUT-01.md) and
uses its nine validated, compiled maps. No arbitrary XKB files are fetched.

## Implemented source changes

The keyboard owner now supports an ordered enabled-layout list, a distinct
default slot, add/remove/reorder operations, and guards against duplicates and
removing the final layout. Registry metadata supplies native and English names,
variant labels and short indicators for those same nine map IDs. Keyboard
model, shortcut, repeat settings, ordered layouts and default slot are encoded
in an account-scoped version 2 KV record. The previous six-byte SUNINPUT-01
record is accepted as a one-layout migration. Account UID is still supplied by
the authenticated login path.

The single shortcut handler defaults to Left Alt + Shift and supports Super +
Space. It advances on release of a participating modifier or Space,
so Alt+Shift+Tab and other chords that include another key do not switch. The
Right Alt path remains AltGr. Switch state is cleared on focus reset. The
existing display poll label now uses language identifiers such as EN, FA, DE,
FR, AR and RU.

The Control Panel has a Keyboard page backed by the registry and account KV
settings. Its source includes model selection, language rows, add/search UI,
layout preview, ordering/default/removal controls, shortcut selection and
repeat controls. The Preview view samples the selected compiled mapping. The add dialog requires selecting a row and confirming with Add; the options
action describes the exact compiled variant. Control Panel applies authenticated live changes through sunlight-kbd and
persists preferences in account KV. Non-ASCII keyboard labels use Sun Font
InputFonts for advanced shaping. The original measurements below predate
the live integration.

## Original hosted verification

`cargo test -p sunlight-kbd --lib --target x86_64-unknown-linux-gnu` passed 15
tests with one ignored timing test. It covers the existing mapping regressions,
layout list operations and serialization, shortcut edge handling, AltGr and
Alt+Shift+Tab. The Control Panel test binary compiled with
`cargo test -p sunlight-control-panel --features native-svg --target
x86_64-unknown-linux-gnu --no-run`.

The hosted release microbenchmark measured 1,000,000 make/break pairs in
35.33 ms, 1,000,000 selections in 4.99 ms and a 1,352-byte keyboard state on
the host. These do not measure switch latency through Display, persistence IPC,
input-to-text latency, Smart Bar idle CPU or native process memory.

## Smart Bar and live state

[The selector](SUNINPUT-02A.md) now sends revision-checked selections to
sunlight-kbd. Display defers shortcuts until TTY has been released. Display,
Vortex and the open Keyboard page drain SunBus and reconcile owner snapshots.
Changing a layout from either UI updates the other one. The native run used
English US and Persian ISIRI 9147. The alternative Super+Space shortcut now
preserves ordinary spaces. Alt+Shift retains individual modifier edges for
Alt+Tab, Alt+F4 and other combinations.

## Shutdown investigation


The local preserved evidence was inspected read-only. The isolated SUNINPUT-01
VM is still running. Its SSH endpoint on port 22291 rejected the configured
public key; no guest command was executed, no QEMU signal was sent and no disk
was changed. The captured VFS snapshot reports no open descriptions, pending
blocks, transport work, mappings, flush, or retained data. Two committed
active leases (parents 1 and 2) remain at shutdown and VFS returns errno 16.
The 20 KiB retained-DMA value is a fixed estimate emitted by a kernel
inventory helper and does not establish that DMA was outstanding. The captured
logs do not identify the lease owners or the exact refused operation. No
matched pre-SUNINPUT-01 baseline trace is available. There is no demonstrated
root cause, so no shutdown or filesystem repair was made. Details are appended
to the SUNINPUT-01 record and JSON ledger.

## Original native qualification limits before SUNBUS-01

The original SUNINPUT-02 run built no isolated image. SUNBUS-01 subsequently used a fresh disposable installation. The following limits describe the earlier run. The running protected shared DevVM at
generation 61 and protected generation 60 were left untouched. The preserved
SUNINPUT-01 guest was not stopped. As a result, this work has no native
screenshots, no QEMU-generated or physical keyboard qualification, no
multilingual desktop run, no UAC or multi-user test, no USB reconnect test,
and no ten-cycle shutdown series. The earlier sidebar telemetry failure and
unexpected workspace transition after first USB detach remain open.

The results ledger records each unrun measurement as `null`; it does not infer
performance from the hosted microbenchmark.

The Control Panel suite passed all 24 tests. The isolated Vortex sidebar test
was rerun with the correct binary target and reproduced the SUNINPUT-01 failure
at `sidebar.rs:1076`: `assertion failed: sidebar.observe_telemetry(None)`. The
sidebar source was not changed in this milestone, so this remains classified as
pre-existing.
