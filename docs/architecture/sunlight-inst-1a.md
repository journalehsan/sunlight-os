# SUNLIGHT-INST-1A — installed desktop

## Daily development VM

For an existing installation:

```sh
./tools/vm.sh config dev
./tools/vm.sh config dev --memory 2G --cpu 4
./tools/vm.sh config dev --firmware uefi --network none --gpu virtio --resolution 1280x800
./tools/vm.sh info dev
./tools/vm.sh start dev
./tools/vm.sh stop dev
./tools/vm.sh restart dev
```

For a new name, first follow [creation and installation](sunlight-inst-1.md).
Edit settings while stopped. Memory is 512–65536 MiB; CPUs 1–64.
Use bios or uefi, none or user networking, kvm or tcg acceleration.
VirtIO accepts a preferred scanout size (800x600 through 3840x2160);
actual modes depend on the guest. Use auto for standard VGA or the
1280x800 VirtIO default. Headless is per launch. Config edits reuse the
same disk and firmware state. A running restart requests powerdown first.
On older builds use Shutdown on the login screen or run shutdown in
Terminal. A timed-out stop leaves the VM running.

The profile (alpha or compatibility) selects the release for comparison
and the next explicit installation. It cannot change the running kernel.
Info verifies the local release set against its ISO and compares payloads
with the same installation UUID. ISO SHA-256 identifies each build;
container-only differences do not require replacement. Missing or mixed
artifacts yield unknown. Starting an older image is independent of this
check. Reinstallation is manual and discards the disk, snapshot and
firmware variables. This is not an upgrade. Home and root remain volatile.

## Qualification — PARTIAL

[Results](sunlight-inst-1a-results.json). Native evidence is local under
`target/inst1a/`. The original INST-1 report and failures remain intact.
All mutable tests used disposable managed disks. No dev VM operations.

**Wise Owl — PASS for local greeting turns.** The retained response-final
and reproduced typed/enter captures show a focused composer with hello.
The window moves between launches; reusing a click can miss the composer.
Even with correct input, sunlightd required the MemoryDB endpoint via
After. VFS denied mkdir under /state/wiseowl-memorydb, suspending identity
initialization. Brain never started, so endpoint lookup could not deliver
SubmitTurn. No evidence implicated malformed replies or processing.
Keep MemoryDB optional via Wants, retain VFS ordering and authentication.
Brain loaded 9 foundation records, registered and answered with storage
still unavailable. No persistence claim.

On the final build see finaltyped.png, finalpair.png (hello and hi),
finalclosed.png, newgeometry.png and again.png (third reply after reopening).
final.log shows window detachment and exit 0 for PIDs 43 and 45.
The newly active Brain originally polled three endpoints and yielded,
using nearly one host core even with the console closed. A 10 ms bounded
receive on the primary endpoint allows sleep while polling lifecycle
sources. Six-second KVM samples on one CPU, 2 GiB, BIOS (owlmetrics.log
and idle3.log): desktop/open/closed 99.66/99.83/99.83% before and
24.16/25.33/24.00% after. Managed frames 60634/61695/60637 after the
change. These are whole-VM observations, not per-process allocation or
proof of zero residual resources. Rebuild Brain with
`bash tools/build_wiseowl_brain.sh` before `./tools/build.sh --release`
when changing its source; packaging preserves prebuilt gate binaries.

**Host power — PASS on Q35.** Original PM1 enable was zero. The first
rebuild also reused a stale powerd ELF (matrix.log); kernel packaging
now tracks the service. PowerCtl 2 exposes fixed-button status to root
powerd. The kernel uses the FADT PM1a I/O block, enables bit 8 and
acknowledges that bit only. Powerd checks on receive or 500 ms timeout;
no SCI interrupt handler is required for this latched event. It requests
generation-bound logout from sessiond, checks Stopped or absence, and
invokes ordinary PowerCtl 0. Sessiond owns account revocation and shell
teardown. Ordinary immutable disk boots have no writable persistent root
to flush. Existing protected VFS SettleShutdown and inventory checks
remain conditional; durable filesystem settlement was not exercised.
Require button acknowledgement, desktop settlement, ACPI S5 and stopped
lease together. A timeout, QMP reply or process disappearance alone is
insufficient. No forced exit counted.

**Matrix — PASS before the final Brain idle change.** matrix2.log and
qa2a1 through qa2a11 JSON/log files record ten consecutive KVM desktops
on one installation, alternating one/four CPUs, 512 or 2048 MiB, BIOS
and OVMF. Nine host stops, Terminal shutdown on ten, TCG BIOS login
shutdown on eleven. Offline snapshot before five, restore before six.
The original release ISO reached Vortex and guest S5 (iso.log).
Final release retested conversation, cleanup and host S5, not the full matrix.

**Debug gate — BLOCKED, pre-existing.** Original inst-regression.log had
empty serial output; its exact failure remains unknown. In an isolated
archive of a7091807a, supply the same ignored CP437 fonts, hello-linux,
helios-note and wiseowl inputs to both runs. Run tools/test.sh, overlay
the INST-1 main, libc mem and retired installer files and repeat.
headgate.log and matched.log both reach PMM and panic at accounting.rs:313
before namespace startup. Both report zero reserved frames; nm on the
matched debug ELF locates both boundary symbols at ffffffff80000000.
The image containment assertion consequently fails. This reproduces
a debug image layout problem independent of INST-1. The release works;
no assertion or gate was relaxed. Earlier missing build inputs are
separate from the two completed runs.

**Soak — PARTIAL.** Original installed Alpha, KVM one CPU, 1 GiB BIOS,
32 minutes, 31 observations (soak.jsonl, soak.log). Sampling targeted
one minute; QMP contention missed minutes five and six and delayed
some readings. Terminal, Files, Wise Owl, Alt+F4, menu, calendar and
idle periods recur. Round4 captures prove movement; resize attempts
did not establish changed geometry. Managed frames returned to 60239
from 61295. QEMU resident pages ranged 56895–162626 under concurrent
build load and fell again; RSS includes host overhead. Allocation stayed
211161088 bytes. CPU averaged 37.95% of one core. Event totals include
creation, exit, endpoint, window and VFS activity, not live inventories.
Guest thread counts, independent physical backing, live VFS/IPC/display
counts and a full-duration final-build run remain unqualified.
