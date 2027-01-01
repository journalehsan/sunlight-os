# HELIOS-STACK-01A · Thread lifecycle, GNU futex and guards

[Matrix and measurements](HELIOS-STACK-01A-results.json) · [Evidence checksums](helios-stack-01a-evidence/SHA256SUMS) · [Historical PARTIAL](HELIOS-STACK-01.md)

## Native lifecycle contract

The reviewed base is 7cacc324a. Changes after bd41b05d8 introduced the PID observer, overlapping worker control and documentation. No intervening runtime change. See [ownership](ownership-boundaries.md), [native bridge](../../sunlight-libc/src/pthread.rs), [spawn](../../sunlight-libc/src/thread.rs), [dispatch](../../kernel/src/arch/x86_64/syscall.rs), [admission](../../kernel/src/sched/thread_admission.rs), [publication](../../kernel/src/ipc/vfs_registration/worker.rs) and [retirement](../../kernel/src/sched/mod.rs).

| Stage | Owner, references and success boundary | Refusal or cleanup |
|---|---|---|
| Request | libc validates entry and output, reserves a unique token and one of 64 outstanding controls under lock | EINVAL for invalid inputs, EAGAIN for token or control exhaustion, ENOMEM unwinds allocation |
| Runtime admission | C trampoline and control reference remain private until spawn succeeds | Unlink and free failed control, restore count |
| Stack and TLS | libc owns separate eager private RW/NX NO_MERGE maps, 512 + 2 pages here. Prepare TLS image and TCB, place entry and argument at aligned top minus 32 | Failed TLS mapping releases stack. Failed preparation or syscall releases both. No automatic native worker guard |
| Initial state | Syscall 22 snapshots descriptors for this C path. 158 explicitly shares them. Validate startup pair, allocate 32 KiB kernel stack, construct VM borrower with FS base, FX state, saved RIP/RSP and RDI/RSI | Invalid pointers or failed copy reject before insertion. Fallible inheritance and heap refusal drop owned resources |
| Registration | Scheduler lock checks live owner, cancellation, VM generation, global charges and safe slot. Reserve process vector and per-core ready queues. PID is checked max plus one including private children and retained slots, bounded to u32 here | Reject exhaustion without wrapping. Finished and pinned borrowers stay charged. Free bytes alone do not prove contiguity |
| Publication | Routed worker waits as a private child for VFS retention. Resume verifies creator, registration, snapshot, source receipt, session and slot again. Transfer once, enqueue and return TID. libc publishes handle fields under lock | Abandon or roll back private child on failure, settle receipt before reuse. Native admission/publication refusal maps to Again |
| Execution | Scheduler owns runnable state, placement, pins and kernel continuation. VM owner holds ledger, private frames and shared quota | Keep VM alive while borrowers remain. Exit group follows existing cancellation and final close |
| Completion | libc stores result, publishes EXITED and wakes waiters. Kernel marks Finished and retires only off-core, unqueued and unpinned | Completed control may outlive task. Reaped kernel slot alone does not consume result |
| Join | Exclusive joiner waits on state, claims EXITED, checks syscall 156 for same-VM retirement or absent old TID, then acquires return value | EDEADLK for self, invalid/detached/duplicate claims refused. Back out failed claim before release |
| Reclamation | libc unmaps stack and TLS and frees control. Detached controls use a later sweep. Scheduler releases borrower resources with zero private VM frames | Bare handles need explicit management. Unmap does not rewind VA cursor. Group teardown releases remaining mappings |
| Settlement | Last VM user, VFS close and scheduler reap release tables, leaves and descriptors. Compare matching idle boundaries | Distinguish reusable vectors and descriptor slots from live tasks, waits and mappings |

[Bounds](../../kernel/src/process/thread_admission.rs) are 32 workers per VM, 96 globally and 512 task slots. Inheritance permits 128 environment entries, 256 capabilities and 16 KiB total inherited bytes. The construction budget includes replacement capacity, allocator rounding and 2 MiB heap headroom. There is no eighth-thread boundary.

## Historical divergence

[Mixed serial](helios-stack-01-evidence/mixed.serial.gz) lines 73966–74015 and [original raw excerpt](helios-stack-01a-evidence/failure.txt) show PID 1513 and seven zero exits through 1520. The final stack and TLS mappings appeared before 1520 retired in slot 43. The first observable divergence is immediate rollback of that pair before an eighth published worker. Exit 3 skips all joins. Owner reap returned 3868 frames (270 + 7 × 514) and 17 tables. The nearby sample had 43 tasks and 11,252,856 reusable heap bytes. Control reservation and mmap failure are inconsistent with the observed pair. TLS preparation and kernel refusal both reach this rollback. The fixture discards errno. No preserved witness proves a particular VFS, scheduler, allocator or cancellation cause. No capacity, retry or scheduling change is justified.

The baseline rerun on generation 17 completed 54/54 eight-worker launches, 432 verified joins. The separate historical 1 GiB mutex-held variant cannot settle fast publication ordering. DevVM now logs initial scheduler and VFS publication refusals. Intermediate allocation and userspace TLS failures still require separate evidence.

## GNU pthread dependency matrix

| Step | Runtime and ABI dependency | Implemented and observed scope |
|---|---|---|
| Entry | Pinned GNU ld.so and libc 2.44, auxv, arch_prctl, read-only stack limit | Existing 2 MiB policy. The [Linux reference](helios-stack-01a-evidence/linux.trace.gz) uses a 2 MiB soft limit for comparison |
| [Allocate](https://codebrowser.dev/glibc/glibc/nptl/allocatestack.c.html) | NPTL chooses guard, stack, thread descriptor, TLS and reuse. Kernel owns page tables and frame charges | 2,101,248 bytes per default worker, page-aligned. One page guard, remaining 2 MiB includes runtime data. MAP_STACK alone grants no guard |
| Protect | Linux reference uses MADV_GUARD_INSTALL. Helios [advice decoder](../../compat-linux/src/madvise.rs) rejects it. glibc uses [mprotect](https://man7.org/linux/man-pages/man2/mprotect.2.html) fallback | First RW demand allocation has successful PROT_NONE for bottom 4096 bytes and denied ledger access. Subsequent PROT_NONE reservations are eager, then opened for the usable subrange. No executable permission. No claim for direct install/remove advice |
| Create | [NPTL](https://codebrowser.dev/glibc/glibc/nptl/pthread_create.c.html) probes clone3, then falls back to clone on ENOSYS | [Thread flags](../../compat-linux/src/clone.rs) require VM, files, FS, sighand and thread sharing. Existing syscall validates entry stack, installs FS base, publishes parent TID and saves clear address. Group sharing does not imply full signal semantics |
| Execute | Runtime initializes thread-local tag, exercises 128 KiB and returns pointer | Per-worker TLS, unchanged main tag and exact result checked. No AVX/YMM guarantee |
| Synchronize | Mutex contention in lifecycle.c | Observed 128 and 129, private WAIT and WAKE. Same address-space identity and VA. Cross-VM shared backing unsupported |
| Finish | NPTL stores result, exits. Scheduler retires after pin checks | [Clear child TID](https://man7.org/linux/man-pages/man2/set_tid_address.2.html) release-stores zero to validated word, wakes at most one matching waiter. This glibc uses a separate completion word, not necessarily the numeric TID |
| [Join](https://codebrowser.dev/glibc/glibc/nptl/pthread_join_common.c.html) | Runtime loops until completion and collects value | Observed op 265, expected 2, NULL deadline, mask 0xffffffff. PID 47 waited at 0x1000a2bce8 and TID 51 cleared that address with woken=1 |
| Reuse | glibc retains stacks within its cache, can reuse after completion and reset TLS | Ten rounds at each width had the same final frame count as one. DONTNEED and FREE remain unavailable. Group VM teardown releases resident pages. Cache eviction under pressure unqualified |

### Why generation 17 terminated

In [baseline serial](helios-stack-01a-evidence/base.serial.gz), workers 536–539 exit zero. The [PTY](helios-stack-01a-evidence/base.pty.gz) reports glibc's unexpected futex error. Two tgkill calls (234, signal 6) fail, followed by #13 at 0x10000276ea. The pinned libc mapping starts at 0x1000002000. Offset 0x256ea is the hlt in abort, independently checked in [host evidence](helios-stack-01a-evidence/host.txt). The fatal instruction explains status 139 after signal delivery failed. There is no guard fault at that address. The old decoder would reject 265 with ENOSYS. The failing trace lacks operands, so the join trigger is a causal inference from Linux, the error, identical fixture and the corrected guest operand/wake pair. The terminal fault itself is directly identified.

[Decoder](../../compat-linux/src/futex.rs) accepts only untimed WAIT and all-bits [WAIT_BITSET](https://man7.org/linux/man-pages/man2/FUTEX_WAIT_BITSET.2const.html), optional PRIVATE, optional CLOCK_REALTIME on bitset wait. With no deadline the clock flag needs no conversion. WAKE uses the existing signed count. Unsupported timed and selective requests, WAKE_BITSET and unrecognized operations return ENOSYS, zero bitset EINVAL and LOCK_PI EOPNOTSUPP. The scheduler lock still serializes aligned checked read, comparison (EAGAIN on mismatch), registration and blocking with wake and mapping retirement. Replay consumes a pending wake once. No fabricated timeout, change to native deadlines or admission of cross-process aliases. An untimed wait needs a real wake or lifecycle event. Signal interruption, robust-owner recovery and pthread cancellation remain open.

## Reproduction and correction

Generation 18 (47f9eefd9) is a diagnostic intermediate. The 100 fast batches yielded 99 successes and **one failure**. PID 2366 retired workers 2367–2373, then syscall 22 reported publication Identity and immediately released the eighth stack and TLS. It exited 3 and reaped 3868 frames and 17 tables, matching generation 17. The seven completed workers are excluded from join counts. The same guest passed GNU creation, return and join, including 100 ten-round-derived batches per width (1, 4 and 8) and the original threads binaries. It also passed 1,300 native mutex-controlled lifecycles. None rescinds the fast-path failure.

[Retention transport](../../kernel/src/ipc/vfs_registration/transport.rs) prioritizes retirement events at NEXT. After delivery, [derivation](../../kernel/src/ipc/vfs_registration/inheritance.rs) previously rejected any caller barrier in the registration, including another worker exiting between delivery and source, stream or reply validation. [Reply processing](../../kernel/src/ipc/vfs_registration/spawn.rs) could therefore convert a live worker's acknowledgement to InvalidAcknowledgement, mapped by [resume](../../kernel/src/ipc/vfs_registration/worker.rs) to Identity and native EAGAIN. Holding a mutex through creation prevents that particular exit ordering.

[Production-helper regression](../../kernel/src/ipc/vfs_registration/spawn_tests.rs) publishes one worker, delivers the next request, retires the first, checks derivation again and requires publication with the original barrier still pending. [Before](helios-stack-01a-evidence/before-fix.txt) fails precisely at the second authorization. Commit 49c8f0b9d records whether delivery was clear of all barriers. Only an already delivered worker can proceed through a later full sibling exit in the same VM generation. The parent, creator and child are excluded. Metadata-only withdrawal, prior pending work, unrelated VMs, expired or detached claims, stale receipts and parent exit keep their checks. No change to NEXT priority, deadlines, service ownership, snapshot checks, task limits or EEVDF. The negative control checks metadata withdrawal alone. Process spawn and exec receive no exception. The original trace cannot distinguish every Identity subcase, so historical attribution relies on reproduction and the controlled interleaving.

## Provenance and controls

Only .sunterm-02-vm was selected. VM 027e2ea7-2a55-44ae-a3a2-34141f9a19cc, installation 8e5d2848-c29e-48b4-85e2-861406ec1b15, Home 966353ea-2dde-4302-8dd8-046ffbbc8b2c. QEMU 11.2.0, Q35 UEFI, TCG max, two CPUs, existing 16 GiB IDE qcow2 and VirtIO Home/State. User networking is required for the installed loopback SSH PTY on port 22953. Guest timed can contact NTP. No networkless claim. Host available space and resource limits are in [host.txt](helios-stack-01a-evidence/host.txt). No replacement VM, ISO or installation. An intermediate build was discarded after a hosted test refreshed its own lockfile. The lockfile was restored. A subsequent instrumentation compile failed in the host ledger target and was corrected before deployment.

Use tools/vm/dev.sh with SUNLIGHT_VM_DIR set to the absolute isolated directory. Build from a clean tree, deploy while stopped, start --headless, verify and version. Capture interactive ssh via script -qef -T NAME.time -O NAME.pty. See the saved launch arguments, version triples and shell transcripts. Use tools/vm.sh config dev --memory N only when stopped.

[MIT originals](../../tools/helios-dynamic-elf/gnu/stack.sh) and [new recipe](../../tools/helios-dynamic-elf/gnu/lifecycle.sh) use the existing native archive and GNU runtime. [lifecycle.c](../../tools/helios-dynamic-elf/gnu/lifecycle.c) creates ten batches per process with mutex held through creation. Every worker verifies 128 KiB and TLS on return. The main thread checks each result and joins partial batches on creation failure. No worker retry. Offline mcopy added only syncnat and syncgnu to Applications/Stack.sunapp/Program on isolated Home. Linux reference uses the same GNU binaries with ulimit -Ss 2048 and target/stack01/measure. See [output](helios-stack-01a-evidence/linux.txt) and separate strace. Ubuntu 24.04 os-release, 7.2.4-1-cachyos, GCC 16.2.1, GNU ld 2.47 and glibc 2.44. No Arch comparison. No proprietary program executed.

## Hosted qualification

Run bash tools/helios-dynamic-elf/gnu/tests.sh for [414 passes, six ignored](helios-stack-01a-evidence/tests.txt) including eight resolver tests. Relative to 410, two tests exercise the decoder and two exercise publication ordering. The VFS host harness compiles production registration helpers against modeled process records. Run cargo test --offline --target x86_64-unknown-linux-gnu --lib -p PACKAGE for the separately reported overlapping [kernel](helios-stack-01a-evidence/sunlight-kernel.txt), [compat-windows](helios-stack-01a-evidence/compat-windows.txt) and [sunlight-libc thread filter](helios-stack-01a-evidence/sunlight-libc.txt) suites (261, 7 and 5 passed respectively). Also run python3 tools/threading_t2_host.py (12), tools/threading_t2_allocation_host.py (8) and tools/threading_t4b_host.py with an unused output directory. [Futex controls](helios-stack-01a-evidence/futex.txt) use production syscall, wait, wake and expiry helpers with host VM and trap adapters. The harness now includes the real decoder and R9, models the intervening bus field and fails if an unrelated absolute deadline is invoked. The [ledger](helios-stack-01a-evidence/ledger.txt) test uses rustc --edition=2021 --test tools/tests/main_stack_ledger.rs. Do not sum overlapping suites or infer native fault-injection coverage.

## Stack and accounting interpretation

The main stack reserves 512 pages plus two guard pages and commits four initially in the tested images. This saves 508 pages (99.21875%) relative to eager commitment. DEV-STACK counts new leaves, so seed plus growth measures peak resident main-stack pages until release. Stack pointer depth and a worker's private RSS cannot be inferred from that figure.

The GNU single, four and eight worker runs returned 691, 2230 and 4282 private frames at owner reap. The 513-frame marginal cost per additional worker agrees with [mmap](../../kernel/src/process/mmap.rs) retaining eager PROT_NONE for subsequent reservations. PROT_NONE is represented by inaccessible leaves. The first demand-backed stack and runtime storage together account for the difference from a simple PIE. No isolated first-worker page count follows. Repeated reuse does not multiply the frame totals by ten. The native control returns 283 frames after repeated successful unmaps. Count 512 stack pages and two TLS pages per native worker before page-table overhead. Extra freed pages on individual unmaps include empty page tables.

DEV-PROTECT samples after real protection changes. For the first range the recorded address is the guard. For a writable range the check covers the preceding page. The log checks both ends of a page under the VM lock. Ownership checks, protected-region refusal, W^X and NX mapping remain in the existing mechanism. No executable-stack grant, new fault probe, guard growth below the floor or independent rerun of the historical boot fault suite.

A lifecycle row tracks sequential foreground acquires, leader seed PID, worker exits and reaps, clear notifications, actual wakes, successful stack/TLS unmaps and leader status/frames. Validate joins against the PTY including partial errors. Counts exclude failed processes. The sampled DEV-MEM and DEV-RESOURCES rows are system totals. Compare identical SSH prompt boundaries and post-logout boundaries separately. EXEC heap maxima are instrumented acquisition checkpoints only. No continuous kernel heap maximum, exact per-stage RSS, simultaneous completed-control census, per-stack TLS byte high-water, complete scheduler pin or wait-record census is available. The final zero-open checks and reap provide end-state evidence. Do not equate parked SSH work with a fixture leak.

The guest monotonic measurements are batch latencies. Create spans pthread_create calls including admission and scheduling. Work is mutex release through the last worker's final timestamp before return. Join spans release through collecting all results and overlaps work. Ten-millisecond quantization explains zero readings. The timed fixture does not isolate a single kernel transition. Command timings in the shell observer include PTY transfers, loader overhead and scheduling. Compare widths within the same VM and RAM configuration only. Linux strace and guest diagnostic events are separate from host reference timing. No benchmark or speedup claim.

## Executable-stack and compatibility boundary

[Hash and header check](helios-stack-01a-evidence/vendor.txt) used sha256sum -c against [the original list](geekbench-00-evidence/files.sha256) and readelf -lW. All five unchanged 6.7.3 files matched. The launcher requests RW and both workers RWE via GNU_STACK, size zero, alignment 16. The [prior observation](helios-stack-01-evidence/vendor.txt) records an AVX2 worker actually requesting 8,392,704 bytes RWX and guard advice on Linux. No comparable runtime evidence for x86_64 and no demonstrated stack instruction execution. Helios keeps the initial stack NX and denies writable executable mmap. Neither generic glibc success nor a header alone authorizes execution. No supported NX alternative established for this version. Seek [vendor confirmation](https://www.primatelabs.com/contact/) and independent architectural review. Do not alter the binaries or waive W^X.

[GEEKBENCH-00](GEEKBENCH-00.md), [01](GEEKBENCH-01.md), [01A](GEEKBENCH-01A.md) and [01B](GEEKBENCH-01B.md) remain the acquisition, GNU startup, large mapping and immutable staging record. The retained executable snapshot still does not bind later library opens. General identity stays PARTIAL for LINUX-DSO-01. Process clone, dynamic execve and wait4 belong to LINUX-PROCESS-01. AVX/YMM preservation stays unqualified under HELIOS-SIMD-01. Keep system reporting in LINUX-SYSINFO-01 and the earlier pre-kernel 512 MiB Limine failure in BOOT-LOWMEM-01. Diagnostics remain BLOCKED on technical and licensing prerequisites. No vendor deployment, execution, activation, result generation or submission. GEEKBENCH-02 and subsequent authorized benchmark, official Browser publication and matched comparison remain deferred.

Installed boot and first-request shutdown, warm restart, mount identity scaling, storage contract, final-close and resource accounting retain prior scopes. No new warm restart or durability claim. Storage-error, native cancellation, authorization and MINIX-04 remain BLOCKED. MINIX is experimental and installer defaults unchanged.

## Installed candidate and measured outcomes

Generation **19**, clean Alpha SSH **fca0226c1270f7c6a9f70911f0574305279dba20**. Kernel SHA-256 7e64441367d37acd22a2d202de028c283b1039885bfb13c4a009bce9d5761c25 and resources 815f07bb25c960b5748cdf9420a67e2b7d9cb53de9d431da11a1e87bd9903172. The following aliases identify individual boots. Base and run are generations 17 and 18, four and one are generation 19 at 4096 and 1024 MiB, tight is 640 MiB and cold restores 4096 MiB. [Host and payload hashes](helios-stack-01a-evidence/host.txt) and each .version, .verify and .launch file identify the staged, installed and running guest. SSH verification precedes graphical login. cpufeat exposes XSAVE, AVX and AVX2 but no OSXSAVE or XCR0 AVX. Fixtures target baseline x86-64.

At 4 GiB the two 100-launch fast batches and 100 mixed cycles of one, four and eight workers passed. The ten-round controls each contributed 100 batches per width. The 1 GiB focused runs used two more 100-launch fast batches and 20 batches per width per runtime. In both boots the initial controls also verified native fast and overlapping eight-worker batches and unchanged GNU threads 4, 1 and 8. [4 GiB per-PID evidence](helios-stack-01a-evidence/four.lifecycle.json.gz) separates launches and excludes PE borrowers. The 4 GiB serial trace shows delivered request 9687 progressing to GNU child 8193 across retirement of 8192, and request 12223 to 10449 across retirement of 10448. Multiple checks for one request count once. These observations confirm the interleaving in the shared path. They do not reconstruct an unlogged generation 17 branch.

| 4 GiB workload | Seed + growth pages | Owner frames / tables at reap |
|---|---|---|
| GNU hello | 4 + 0 | 659 / 15 |
| GNU stack 256 / 1536 KiB | 4 + 61 / 382 | 720 / 15 and 1041 / 15 |
| Native stack 256 / 1536 KiB | 4 + 61 / 381 | 73 / 10 and 393 / 10 |
| GNU worker-sized | 4 + 0 | 23029 / 58 |
| Native fast / mutex control | 4 + 0 | 270 / 10 and 283 / 10 |
| GNU workers 1 / 4 / 8 | 4 + 0 | 691 / 16, 2230 / 19, 4282 / 23 |

The GNU static, entry, hello, aligned PIE, shared, TLS, BSS and arguments/environment checks printed eight successes. Graph and reload, bigshared and worker succeeded. The PE gate recorded 25 shell statuses of 42, 25 leader and 25 borrower exits of 42 and 25 stack unmaps of 65,536 bytes. See [shell](helios-stack-01a-evidence/four.shell.json) and [stacks](helios-stack-01a-evidence/four.stacks.json).

### Batch latency at 4 GiB

Milliseconds, minimum / median / nearest-rank p95 / maximum. The [full nanosecond series summary](helios-stack-01a-evidence/four.times.json) includes the same timed fixture from endurance. Each row has 100 batches except GNU eight (1,100). [1 GiB](helios-stack-01a-evidence/one.times.json) is separate. All are DevVM measurements.

| Runtime and width | Create all | Release to last worker | Release through joins |
|---|---|---|---|
| Native 1 | 20 / 20 / 30 / 40 | 0 / 0 / 0 / 0 | 0 / 0 / 0 / 10 |
| Native 4 | 70 / 80 / 90 / 170 | 0 / 0 / 20 / 30 | 10 / 20 / 40 / 50 |
| Native 8 | 150 / 160 / 170 / 190 | 0 / 10 / 30 / 60 | 20 / 40 / 70 / 90 |
| GNU 1 | 10 / 20 / 30 / 40 | 0 / 0 / 0 / 0 | 0 / 10 / 10 / 10 |
| GNU 4 | 70 / 80 / 90 / 90 | 0 / 0 / 10 / 20 | 0 / 10 / 20 / 20 |
| GNU 8 | 140 / 160 / 170 / 250 | 0 / 10 / 20 / 30 | 10 / 20 / 20 / 30 |

### Continuous endurance and the 512 bytes

Each uninterrupted foreground shell ran 100 iterations of native local, GNU stack L, native 8, GNU threads 4, syncgnu 8 (ten batches) and GNU shared. Every tenth iteration loaded the 91,643,512-byte worker. The two independent campaigns each yielded 800 native and 8,400 GNU verified joins with all expected output. Both exceed 20 minutes. The identical 512-byte residual keeps both at PARTIAL.

| RAM | Host foreground seconds | Prompt ticks | Kernel heap start → end | Sampled peak used / heap | Acquisition heap peak |
|---|---:|---|---|---|---:|
| [4 GiB](helios-stack-01a-evidence/four.samples.gz) | 1371.797644 | 41738 → 180746 | 5440040 → 5440552 | 361644032 / 5803856 | 5752512 |
| [1 GiB](helios-stack-01a-evidence/one.samples.gz) | 1534.766738 | 20010 → 175020 | 5439280 → 5439792 | 361512960 / 5803096 | 5751752 |

All four boundaries had 41 tasks, 117 descriptors, 2 pending and 2 deferred, one session, zero replies, receipts and grants. Used bytes were 264052736, private 73932800, shared 16384 and page tables 1716224. Each campaign had 1020 snapshot allocations and unmaps, 9200 zero-frame borrower reaps, zero nonzero exit codes or nonempty reaped FD tables, and sampled maxima of 50 tasks and 169791488 private bytes. Samples include foreground shell setup and release. Host elapsed time uses the foreground markers. Guest ticks span the wider idle boundaries. The full boot peaks in the per-boot files include other tests.

[Historical samples](helios-stack-01a-evidence/ntp.txt) narrow the persistent change to the worker-sized acquisition interval on the earlier 1 GiB boot. At ticks 103560, 103660 and 103760 the kernel heap measured 5484624, 5487264 and 5485136. The clock stepped at 103658. The older 4 GiB boot had 5412944 and 5413456 at comparable staging points bracketing the step at 109512. On the new 4 GiB boot, staging held tasks, descriptors, private, shared and table bytes constant from 109406 to 109806 while heap moved from 5484224 to 5484736 across the scheduled NTP step at 109731. The 1 GiB step at 106800 overlapped a different workload. No SHM ledger growth event identifies the allocation.

The counter is used space in the kernel [LockedHeap](../../kernel/src/memory/heap.rs). The time service's query involves shared storage and DNS/UDP service traffic. Temporal overlap cannot identify a kernel allocation site or prove a time-service cause. A single net step persisted through the campaign without proportional growth. Object count, owner, allocation category, reuse, release and bound remain unknown. No leak or permanent cache classification. Keep the separately established 4088-byte reclaim queue, 20480-byte pair of empty descriptor tables and two private shell demand pages distinct. Do not subtract any of these from the new delta.

### Joined workers on generation 19

| Boot | Native | GNU | Successful native stack / TLS unmaps | GNU clear notifications / actual wakes |
|---|---:|---:|---|---|
| four | 5016 | 9713 | 5016 / 5016 | 9713 / 2590 |
| one | 4220 | 8673 | 4220 / 4220 | 8673 / 2211 |
| tight | 56 | 53 | 56 / 56 | 53 / 20 |
| cold | 16 | 13 | 16 / 16 | 13 / 3 |
| Total | **9308** | **18452** | 9308 / 9308 | 18452 / 4824 |

All 27760 workers exited zero and reaped. The fixtures require successful joins before printing success. Clear before wait legitimately produces zero wakes. No baseline, intermediate, graphical or PE launch contributes. Linux reference threads and syncgnu at 1, 4 and 8 all returned wait status zero, with stack threads OK or ten zero-error rows followed by lifecycle OK.

After the 1 GiB endurance boundary, a separate 500-launch loop completed 193 eight-worker launches (1544 joins included above). [PTY teardown](helios-stack-01a-evidence/interruption.txt) occurred during snapshot staging for launch 194 before acquisition. Shell 12248 and sshl 45 exited 129. The host transcript ends with status 255. No evidence identifies why the PTY closed. The unfinished launch and remaining 306 receive no credit. The snapshot unmapped and transient extra private and shared pages subsided. Last pre-shutdown samples at 4 and 1 GiB had 40 tasks, 114 descriptors, no sessions, 262291456 used, 72228864 private and 8192 shared, heaps 5406368 and 5405608 respectively. These logout samples cannot replace the original baselines.

### Constrained memory, desktop and independent integrity

At [640 MiB](helios-stack-01a-evidence/tight.shell.json) both thread controls and both depths passed. The 91643512-byte worker received Capacity twice (126), separated by successful 32 MiB execution. GNU stack L then passed. No RAM change within the boot. The 1 and 4 GiB campaigns admitted the worker each time.

After orderly shutdown, qemu-img check reported no errors. With the VM stopped, fsck.fat -n examined the 254 MiB Home partition starting at 1 MiB and State. Both returned zero. Free cluster summaries were uninitialized and State's primary and backup signatures differed at 510–511. No repair. Readback of all 46 files via mcopy matched [expected hashes](helios-stack-01a-evidence/expected.sha256) before and after the [cold boot](helios-stack-01a-evidence/cold.verify). See tight and cold .integrity, .readback, .qcow2, .stopped and .settlement files. The restored 4 GiB guest ran native and GNU 1536 KiB, GNU hello and both thread paths. No crash or power-loss credit. The pre-existing Wise Owl DB State Io startup warning persists independently.

Desktop Run opened Terminal. [Native pwd and musl hello](helios-stack-01a-evidence/shell.png), [interactive btop](helios-stack-01a-evidence/btop.png) followed by q, and [Prism pwd](helios-stack-01a-evidence/prism.png) succeeded. Prism exit and Ctrl+W, then native Ctrl+D and Ctrl+W detached the window. [Both Terminal processes reaped](helios-stack-01a-evidence/desktop.txt), leaving the SSH PTY alone until logout returned all 16. The graphical user did not launch the separate SSH user's GNU bundle. Qalculate and additional native dynamic payloads lacked qualified inputs. Final shutdown reached ACPI S5 and left the isolated VM stopped.

To reproduce the summaries, verify SHA256SUMS in the evidence directory and decompress the desired .serial.gz and .pty.gz into a scratch directory with the matching .time file. Run [observations.py](../../tools/helios-dynamic-elf/gnu/observations.py) with --lifecycle or --stacks on serial, --shell or --times on PTY. For one.pty only append --allow-incomplete after the mode. Strict mode rejects the interrupted shell. Opt-in retains its output with null duration and excludes it from latency statistics. Serial files contain selected event families. The .mixed.json.gz files cover only the endurance intervals. Observers and documentation after fca0226c1 do not change the installed candidate.

## Qualification matrix

| Gate | Decision | Scope |
|---|---|---|
| Native thread failure investigation | PASS | Reproduced publication Identity at worker eight. Original errno unavailable |
| Native thread lifecycle contract | PASS | Creation through off-core retirement, join and VM release documented |
| Confirmed native defect correction | PASS | Deterministic before and after plus installed fast launches and observed sibling ordering |
| Native thread creation reliability | PASS | No admission failure in completed generation 19 fixtures at widths 1, 4 and 8 |
| Native repeated thread lifecycle | PASS | 9308 joined with paired unmaps and task reaps |
| GNU pthread architecture audit | PASS | Pinned glibc dependencies and fallback identified |
| Required Linux futex semantics | PASS | Same VM, untimed WAIT and match-all WAIT_BITSET with WAKE |
| GNU pthread creation | PASS | Thread clone, TLS and mutex checks |
| GNU pthread completion and join | PASS | 18452 joins, return checks, clear and reap |
| Runtime-managed stack ownership | PASS | Runtime reuse and final release in tested batches |
| Runtime guard semantics | PASS | Default one-page glibc mprotect fallback only |
| Existing guard and NX protection | PASS | Preserved by unchanged mapping policy, ledger tests and guest protection observations |
| Demand-backed stack efficiency | PASS | Four initial pages, 512 reserved, GNU 65 and 386 at depth |
| 512-byte heap discrepancy | PARTIAL | Unresolved owner and lifetime |
| Thread resource settlement | PARTIAL | Reaps and mapping returns verified, heap delta unresolved |
| Memory-constrained admission | PASS | 640 MiB refusal and recovery, 1 GiB and 4 GiB success |
| 4 GiB focused endurance | PARTIAL | Continuous workloads passed, 512 bytes retained |
| 1 GiB focused endurance | PARTIAL | Continuous workloads passed, 512 bytes retained |
| Existing GNU PIE regression | PASS | Static, PIE, alignment, TLS, arguments, graph and large DSO controls |
| Worker-sized executable regression | PASS | Generic fixture at 4 and 1 GiB |
| Existing PE regression | PASS | 25 launches with expected 42 |
| Independent integrity verification | PASS | Stopped checks, unchanged readback and cold rerun with FAT warnings recorded |
| Graphical Terminal | PARTIAL | Native, musl, btop, Prism and PTY teardown. Graphical GNU unverified |
| Qalculate | NOT_RUN | No qualified input |
| Additional native dynamic applications | NOT_RUN | No additional qualified input |
| General runtime dependency identity | PARTIAL | LINUX-DSO-01 |
| Linux process lifecycle compatibility | BLOCKED | LINUX-PROCESS-01 |
| AVX/YMM context preservation | NOT_RUN | HELIOS-SIMD-01 |
| Geekbench executable-stack requirement | BLOCKED | Worker RWE metadata and AVX2 Linux RWX mapping conflict with NX policy |
| Geekbench worker stack readiness | BLOCKED | No qualified vendor NX path |
| Native Geekbench readiness | BLOCKED | Process, dependency, CPU state, stack and deployment prerequisites |
| Native Geekbench diagnostics | BLOCKED | Technical and licensing prerequisites |
| Native Geekbench CPU benchmark | NOT_RUN | Outside authorization |
| Public Geekbench Browser submission | NOT_RUN | No submission attempted |

**Overall PARTIAL.** The reproduced eighth-thread defect is resolved for the tested lifecycle. The precise historical branch remains inferred. No evidence supports treating eight as a capacity limit. GNU completion works under the documented untimed contract. Neither result settles the heap balance.

**Next milestone — HELIOS-STACK-01B.** Attribute the 512 bytes with bounded allocation-site accounting across the scheduled service interval and a matched idle control. Compare the same boundaries through release or subsequent reuse, account separately for the interrupted PTY, then repeat settlement and endurance. Keep process semantics in LINUX-PROCESS-01 and the vendor stack conflict under independent review. Preserve the original HELIOS-STACK-01 PARTIAL decision.
