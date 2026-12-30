# SSH-THEME-01 — btop qualification and separate kernel proposal

## Process visibility

The installed payload source is [btop 1.4.5](../../Btop.sunapp/README.md).
Its [Linux collector](https://github.com/aristocratos/btop/blob/a1099d075fa914452366b28c67ff171e21a1f02e/src/linux/btop_collect.cpp#L2860-L3031)
iterates numeric procfs entries. It caches comm, cmdline and the status UID,
reads stat for CPU, threads and RSS, and consults statm only for implausible
RSS. It continues on read failures. A disappearing task can leave a stale
row until the next scan.

[Helios procfs](../../kernel/src/linux_procfs.rs) applies `visible` on
enumeration and lookup. Linux leaders require the same UID and self or
foreground signal authority. Native leaders require the same UID and a
shared execution scope or the checked legacy TTY family relationship.
There is no statm node. This explains why a second shell in another tab
can be missing. See [the visibility contract](btop-proc-02-unified-process-view.md).
Native Top telemetry is a separate projection with different access rules.

**Proposal requiring separate review.** Define same-UID read-only process
inspection independently of signal authority. Decide which argv data can
cross execution scopes. Apply the agreed rule on enumeration, lookup and
open descriptor reuse, including PID reuse and exit. Supply statm only
from measured page counts. Retain the existing restrictions on signalling,
other users and protected processes. Requalify the PROC-02 denial cases.

## Memory accounting

The [reader](https://github.com/aristocratos/btop/blob/a1099d075fa914452366b28c67ff171e21a1f02e/src/linux/btop_collect.cpp#L1943-L1985)
converts Cached from KiB to bytes and subtracts MemAvailable from MemTotal
for Used. Helios Node::Memory exports PMM total and free, repeats free as
available, and exports swap. Cached and Buffers are absent. The current
identity is therefore Used + Free = Total. It cannot determine cache size.

**Proposal requiring separate review.** Audit the actual reclaimable file
cache owner and charge resident clean file pages on insertion, eviction
and invalidation. The [FileSystemCache class](../../kernel/src/memory/accounting.rs)
exists but has no producer in this tree. Expose measured Cached in KiB
and add only reclaimable bytes to MemAvailable, bounded by total. Keep
RAMFS backing, zram, unclassified allocations and dirty pages out of the
reclaimable estimate. If the read path retains no file pages, accounting
alone cannot produce a cache increase. Verify cold read, warm reread and
eviction against the same large file before claiming native support.

## Reproduction on Linux x86_64

Run from the workspace root. The second test needs bubblewrap with PID
namespaces, setsid, the checked-in btop executable and a 64-bit Linux host.

```sh
cargo test --target x86_64-unknown-linux-gnu -p sunlight-ui-terminal --features hosted --test hosted resize_redraw_matches_fresh_cells_and_pixels
cargo test --target x86_64-unknown-linux-gnu -p sunlight-ui-terminal --features hosted --test hosted packaged_btop -- --ignored --nocapture
```

The first test compares every cell and in-bounds pixel of a reused PTY
view with a fresh render across four sizes, starting with 048597.63.
The second mounts a fixed meminfo over a private Linux procfs. It verifies
PID, command and user for btop, a separate session shell and sleep. It
observes a short-lived child disappear between samples, without forcing a
race inside a single file read. The panel showed 8 GiB total, 5 used,
3 available, 2 cached and 1 free. The CPU panel reached the right edge
at 112, 178, 132 and 160 columns. These are hosted results.

TerminalView fills the entire view before drawing. TerminalCore preserves
overlap pending a redraw. The native PTY publishes new geometry for
TIOCGWINSZ. The [btop main loop](https://github.com/aristocratos/btop/blob/a1099d075fa914452366b28c67ff171e21a1f02e/src/btop.cpp#L1089)
also checks geometry independently of SIGWINCH. The Linux tests did not
reproduce persistent stray digits or a narrow panel. No speculative clear
was added because clearing preserved rows would lose other programs' data.
