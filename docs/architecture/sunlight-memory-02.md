# SUNLIGHT-MEMORY-02 — native main stacks

19 December 2026 · **Partial qualification. Keep eager as default.** The ordinary
release saved 16,862 managed frames (65.87 MiB) at settled desktop. A separate
leader census attributes 16,863 fewer leaves to stacks. Neither number is a
projection from the historical 32-leader compressed boot.

## Build and evidence

Base ffd522f021617fa53af69868b08b4edcbecbf00f with the incoming
0.3.10901-alpha.3 manifests and lockfile. See [results](sunlight-memory-02-results.json)
for SHA-256 identities and absolute page/MiB snapshots. Evidence root:
`target/memory-02/`. Its build.sh ran `cargo build --locked --release -p sunlight-kernel`
and added only `--features demand_main_stack` for demand. Neither ordinary
image includes new diagnostics. diag.sh built separate main_stack_test,
native_stack_snapshot+demand_main_stack and native_stack_snapshot controls.
No compressed archive, heap change, timer override or service policy change.
The ordinary builds inherit the source tree's damage-only compositor, VFS
and MemoryDB behavior. Each run has a fresh FAT boot/data pair with snapshot
writes, no network, guest RNG, 1280×800 VirtIO 2D and its own input/serial
record. See run.py (adapts display-latency-05/guest.py), decode.py and report.py.
The first control failed in host telemetry address handling after login;
control/ retains that failure. Subsequent runs used the ELF telemetry address.

## Ownership and correctness

* kernel/src/main.rs calls map_boot_user_stack directly for init, VFS and
  TTY (also the gated boot caller). Native service launches through init and
  sunlightd and desktop launches through the shell/session ultimately use
  the normal spawn image builder in process/spawn.rs, as does native exec.
  Eager maps all 512 pages. Demand reserves the same 2 MiB below
  0x7ffffffff000 plus two protected unmapped 4 KiB guards. Boot starts with
  four pages. native_stack_seed sizes strings, pointers, terminators,
  auxiliary data, AT_RANDOM, alignment and red-zone slack before setup_exec_stack.
  No smaller global cap. Linux personality, worker and kernel stacks are excluded.
* The non-present Ring 3 data fault handler checks active VM and owner;
  commit_demand_stack_page requires the matching protected RW region and
  generation. Checked user copies use the same population mechanism.
  Prebuilt tables allow sparse, zero-filled, user RW/NX leaves. Existing
  occupied or swapped slots cannot be overwritten. No page is required in
  the gap. Guards reject touches, not register movement across a boundary.
  A failed commitment leaves its slot absent; a checked multi-page copy may
  have committed prior pages. Stack leaves are resident and excluded from
  anonymous ZRAM selection.
* Exit retires the user page-table graph at VM cleanup. Exec stages a
  replacement, rolls back failed staging and retires the old VM separately
  from final process reaping. A final reap cannot prove old-VM release.
  The diagnostic uses existing scheduler/PMM synchronization at seven
  uptime thresholds, without heap allocation; serial output and page walks
  can perturb those guests. It samples only live native owners. Join seed
  by PID and VM generation. Current commitment equals peak so far within
  that generation; growth counts newly backed pages, including checked
  copies, not hardware fault retries. Depth is deepest accessed PTE in
  pages. Nonstack scans cap at 16,384 pages per owner; capped values are
  lower bounds. SHM counts mappings, not unique frames. ELF includes BSS;
  brk and anonymous pages do not measure allocator live bytes.

## Native proof

ledger.log passed. The unchanged tools/tests/main_stack_ring3.S was built
with gcc -nostdlib -static -Wl,--build-id=none. The runner copied the
9,304-byte ELF to HR06.ELF and invoked /mnt/HR06.ELF from Terminal.
reference/ and fixture/ show argc=2 envc=17 auxv=2, entry 0x401000,
CPL/argv/random-data marker, native terminal result and reap for PIDs
43–45. Three ELF leaves are included in each user total.

| Mode | Eager user frames | Demand user frames | Demand stack | Tables reclaimed |
|---|---:|---:|---:|---:|
| b baseline |515|7|4|8|
| s lowest page |515|8|5|8|
| d sequential and reverse verification |515|515|512|8|

injection/ records STACK-1-TEST PASS: 17 KiB argument, five-page seed,
rollback budgets 0–7, guard and out-of-range rejection, injected growth
OOM, zero fill, NX, duplicate commitment and recovery to PMM baseline.
These are unpublished kernel VMs. No deliberate live guard fault or
live process PMM exhaustion was established. exec/ ran replace.S, touched
a deep page and issued native syscall 31 into sparse mode. PID 43 entered
the replacement and exited zero with 8 leaves and 8 tables reclaimed.
Old-image stack/table counts are unobserved. The gated QT29 handoff
workload was not exercised.

## Desktop accounting

Three independent boots per mode (eager1–3, demand1–3), PC BIOS KVM2,
2048 MiB. QMP seqlock samples use telemetry v6, the same source as Tasks
Monitor. Login is sampled after both login and session foundation.
Desktop anchor is wallpaper decode. No synchronized kernel-init or
core-only physical sample. Compare the representative 180 s snapshots:

| Frames (MiB) | Eager | Demand |
|---|---:|---:|
| Managed used |146947 (574.01)|130085 (508.14)|
| Free |301848 (1179.09)|318689 (1244.88)|
| Unique private |50817 (198.50)|34937 (136.47)|
| Unique shared |14158 (55.30)|13175 (51.46)|
| Kernel core |38715 (151.23)|38716 (151.23)|
| Kernel heap |4096 (16)|4096 (16)|
| Tables |392 (1.53)|392 (1.53)|
| RAMFS data |38738 (151.32)|38738 (151.32)|
| Other |31 (0.12)|31 (0.12)|
| Unclassified |0|0|
| Stack subset, diagnostic |17408 (68)|545 (2.13)|

Used = managed minus free; the managed pool differs by 21 frames. Private
and shared together fall by 16,863 frames. Shared classification changes
by 983 pages; do not attribute that to released SHM buffers. Never add
stack or process mapped totals to physical totals. RAMFS metadata is
unavailable. Zero separate graphics/kernel-stack charges do not imply no
buffers or stacks. Native screenshots: eager1/tasks.png and demand1/tasks.png
after idle; opening the monitor adds a process. Individual private rows use
ordinary process metrics matched by name; missing private values are null.
See JSON for each service, seed, peak and residual. sunlightd reached
154 pages (616 KiB), ran through service activation and desktop operation;
its 206 private pages include 52 non-stack. Startup alone exceeds 512 KiB.

## Performance and compatibility

Parallel guest runs measure host-observed readiness under contention.
One eager and no demand idle boots selected TSC; the rest selected ticks.
Treat timings and CPU as descriptive. Median login 45.13 / 44.49 s,
desktop 46.64 / 46.00 s, Terminal visible 190 / 150 ms, 60–180 s busy
6.80 / 6.69 percent. bench-* used different clocks. Both bench2-* runs
used TSC/one-shot: 512 FAT samples each, matching checksum 2398395845;
median/P95/max ms 1.445/1.983/4.491 eager and 1.403/1.971/5.248 demand.
No median or P95 regression in this pair. Independent IPC tail, first-fault,
creation, teardown and allocation timing/count distributions remain open.

KVM1, KVM4, Q35 OVMF KVM2, TCG2 and 1 GiB BIOS demand reached Terminal
and guest S5. 768 MiB reached login and session readiness with repeated
TIGHTEN requests but missed wallpaper readiness. 512 MiB missed login;
no S5 proof in either failed guest. No forced capacity changes. Zero
settled ZRAM does not qualify active swap or physical hardware.

apps/ witnessed Files, Edit, both dialog launches, Calculator, Calendar,
Tasks Monitor, Preferences, Voice Recorder and Terminal. Its harness PASS
covers shutdown, not every requested action. Reminders, Melody Mina and
second Edit visibility were not confirmed. Navigation and save inputs
are not file-content proof. Move/resize/minimize/restore and ordinary
closure/relaunch across all applications remain incomplete.

## Exit and activity accounting

cycles/ ran 34 b/s/d triplets (PIDs 43–144), 102 Ring 3 markers and
102 successful terminal and reaping receipts. Removing three image pages
per exit gives 17,714 stack frames reclaimed (408 seed, 17,306 growth)
and 816 page-table frames, with zero reported swap blocks or cleared
IPC entries. First pre-launch and last post-reap free samples both read
313,440 pages. Telemetry can lag a short process; receipts establish
the per-exit counts. This covers repeated fixture processes, not a full
GUI close cycle or an inventory of every resource class.

The separate apps/ guest went from 130,085 pages at idle to 150,343
after Voice Recorder, still 150,343 at the attempted recovery checkpoint
and 155,592 with Terminal. Concurrent windows remained; this does not
isolate cache retention or demonstrate return to GUI baseline.

The paired diagnostic census uses guest uptime 160 s in both runs;
the later demand sample at 190 s includes Terminal and its shell.

## Ranked follow-up measurements

These are overlapping views, not an additive budget.

| Rank | Consumer | Pages | Next measurement |
|---|---|---:|---|
|1|RAMFS file data|38738|Asset residency, duplication and reclaimability|
|2|Kernel core|38716|Separate fixed structures from image and reservations|
|3|VFS private excluding stack|23065|Separate static arenas from metadata and cache occupancy|
|4|Vortex ELF + anonymous|7034|Buffer lifetimes and retained allocator capacity|
|5|Dialog ELF + anonymous|5096|Idle arena retention|
|6|Kernel heap|4096|Live versus reserved bytes|
|7|TTY non-stack|3413|Buffer high water; 2600 anonymous pages|
|8|Display non-stack|3305|Surface ownership; 3048 anonymous pages|

No measured allocator live/retained split, shared-library breakdown or
independent VFS cache byte count. Prioritize measurement of VFS and RAMFS
before changing allocation. No unrelated optimization is justified here.

## Decision

1. Native correctness: partial; positive Ring 3 and kernel injection pass.
2. Physical savings: demonstrated.
3. Core compatibility: passed observed ordinary startup and service use.
4. Desktop compatibility: partial; missing UI and file round-trip evidence.
5. Reclamation: repeated exit passes; replaced VM accounting incomplete.
6. Production readiness: blocked by lifecycle, UI and performance gaps.
7. Default activation: no. Omit demand_main_stack for eager compatibility.
8. SUNLIGHT-MEMORY-03: measurement candidates identified; production
   progression blocked. No post-activation build applies.

