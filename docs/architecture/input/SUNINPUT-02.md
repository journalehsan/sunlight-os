# SUNINPUT-02 — graphical keyboard settings and desktop integration

**Status: partial; native qualification not run.** This work builds on the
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
Space. It waits for the participating modifier to release before advancing,
so Alt+Shift+Tab and other chords that include another key do not switch. The
Right Alt path remains AltGr. Switch state is cleared on focus reset. The
existing display poll label now uses language identifiers such as EN, FA, DE,
FR, AR and RU.

The Control Panel has a Keyboard page backed by the registry and account KV
settings. Its source includes model selection, language rows, add/search UI,
layout preview, ordering/default/removal controls, shortcut selection and
repeat controls. The Preview view samples the selected compiled mapping. The add dialog requires selecting a row and confirming with Add; the options
action describes the exact compiled variant. Persistence changes are read on
the next authenticated session activation. This patch does not add a live
Display configuration operation.

## Verification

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

The existing Vortex callback continues to receive the actual active two-letter
indicator from Display through the established event-poll path. Its language
selector menu and authorized immediate switch action are not implemented. The
Control Panel save path does not mutate Display's live state. There is no
independent keyboard copy in Vortex.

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

## Native qualification limits

No isolated image was built or deployed. The running protected shared DevVM at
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
