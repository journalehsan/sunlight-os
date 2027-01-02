# LINUX-PROCESS-01 • independent Linux children

**Partial engineering admission.** Four primary Cloud boots passed the restricted static Linux profile. The exact HELIOS-STACK-01B source, general glibc process creation, full failure injection and installed acceptance remain open. No installer, historical media, MINIX-04 disposition or protected application was involved.

## Pull request integration update

After the original qualification, upstream merged HELIOS-STACK-01B in PR #1. The review branch now incorporates main at `ee40b4931`, including `e8aeb0317`. It keeps the upstream in-place VFS registration implementation and allocator-free scope validation. Both runner commands are available. The provenance gap below describes the original runs and transfer artifacts. The recorded kernel hashes, stack measurements and gate decisions apply to the pre-integration build. Do not extrapolate them to the merged tree.

## Provenance and environment

The workspace had no repository, previous bundle, target cache, Rust or QEMU at discovery. The public journalehsan/sunlight-os repository provided a full history with main at d44a697219166160f7b697d663bc2a320038e68c. fca0226c1270f7c6a9f70911f0574305279dba20 is an ancestor. No branch helios-stack-01b, object e8aeb0317 or equivalent complete diagnostic series was found locally or through the remote checks. The tree contained STACK-01 and 01A. The linux-process-01 branch is independent work from d44a69721. The reported 93 workers, stack reductions and 512-byte discrepancy belong to the previous execution. Never use this branch to overwrite a local 01B branch. Reconcile both histories and rerun before integration.

| Cloud discovery | Observation |
|---|---|
| CPU | 5 visible, affinity 0–4, cpu.max 400000/100000, effective four cores. Three Cargo jobs |
| Memory | 18,440,076 KiB total, 17,778,432 KiB available at discovery, 16 GiB cgroup maximum. 1024 MiB per guest |
| Disk | 30 GiB initially free, 3.6 GiB at late snapshot. Native target 3.2 GiB, hosted target 2 GiB, VFS tests 885 MiB, integrated run 513 MiB |
| Tools | Rootless nightly-2026-09-01, Rust 1.100, host GNU and x86_64-unknown-none, llvm tools, locked dependencies fetched. Limine v8 binary tree, xorriso, QEMU 10.0.13. KVM compiled but no device. TCG max |
| Execution | No shell CPU time limit observed. Diagnostic timeout 180 seconds, integrated runner 300. No prior 01B command recovered. Started from tools/native-c/guest.py --linux-actor and its hybrid BIOS guest, also tried UEFI |

See linux-process-01-evidence/ for cap, cap-final, command records, tests, receipts and compressed logs. The cloud scripts in the archive record local paths and overrides. Run the repository command below on a configured checkout.

## Architecture and ownership

| Strategy | Trade-offs |
|---|---|
| A. Bounded eager copy, selected | O(reserved pages) walk, O(present pages) frames and copy time under scheduler and PMM locks. Existing private VM reclamation and Ring 3 retention suffice. Bounded latency remains a concern for servers. Reject other VM borrowers |
| B. Copy on write | Avoids copying most pre-exec pages. Would require frame refcounts, fault-time ownership splits, shootdowns, protection changes, rollback and borrower synchronization across CPUs. Future extension under the same publication contract |
| C. Spawn and exec only | Cheapest memory path, works with SunExec launch authority and explicit input descriptors. Cannot resume both continuations or observe arbitrary pre-exec writes. Suitable for a separate spawn API |

Linux translation in compat-linux/src/lib.rs feeds kernel/src/arch/x86_64/syscall.rs. The native context-free fork entry still refuses. Under vfs_c2e_candidate the raw fork and clone(17, NULL) paths prepare a boxed process, fresh supervisor stack and private address space. The caller must own the Linux VM, have no unreaped VM borrower, active signal frame, service identity or excluded application/computation/termination state. The thread resource constructor supplies storage only. The new group owns its VM and gets its own TGID. The kernel saves the syscall return RIP, user RSP, registers and flags, returns zero through the child's IRET frame and returns the PID to the parent after publication. The existing pthread flag validator handles the other clone path. No process TID-pointer flags, shared filesystem/files/VM requests or non-SIGCHLD process profiles are admitted.

Process identity uses scheduler allocation, the VFS PID bound (0xffffff), pending reservations and parent incarnation. Credentials, capability vector and restrictions, nice, affinity, cwd, environment, terminal association, executable metadata, FS base, signal mask and supported dispositions follow the parent. Pending waits, robust registration and clear-TID state start empty. This does not qualify sessions, process groups, signal delivery to parents or general capability delegation. Retention uses the existing ordinary spawn adapter, capability broker, VFS identity and receipts before readiness.

kernel/src/process/fork.rs checks at most 4096 ledger pages (16 MiB including reservations). Private ELF code, data, BSS, brk, anonymous and main stack pages receive distinct frames with checked ledger/PTE protection. ELF generations and main stack owner are rebound. Guard holes and uncommitted demand stack or demand anonymous pages remain absent. Shared regions, other backings including unsupported file mappings, runtime thread stacks and inconsistent leaves fail closed. No retained shared user frames. FS base alone does not establish support for arbitrary TLS mappings. NX and guard policies remain, with no direct child execution-fault qualification. A failed leaf install frees the new frame. Aborted regions cancel their reservation and private page tables are walked for reclamation. Fixed total page admission does not guarantee PMM availability.

An independent FD table uses a fallible snapshot and existing description references. The admitted set is basic streams, service-backed standard descriptors and pipes. VFS derives streams with service tokens. Descriptions share position while descriptor close and CLOEXEC flags are local. Arbitrary service file FDs beyond stdio, sockets and other special objects are outside the profile. A child write, close and parent write produced exactly "offset ok". General regular-file offset coverage is hosted. Transfer barriers now fence both the old and new caller identities. A new retain stays queued behind unresolved retirement work. No service-private objects are copied into kernel structures.

wait4 matches positive PID or -1, checks parent PID and generation, and accepts only zero or WNOHANG with null rusage. Under scheduler lock it chooses ECHILD, zero, consumption or blocking with syscall replay. A reaper wake follows physical cleanup, covering exit-before-wait and wait-before-exit. A pending slot retains the completion until consumption or existing parent retirement. Status is (code & 255) << 8. Linux strace confirmed a bad status pointer consumes the exit before EFAULT. The next wait returns ECHILD. Unsupported options return EINVAL, group selectors and rusage ENOSYS. Normal exits only. No signal/core/stop/continue status qualification. exit terminates the caller, exit_group targets TGID siblings. Existing thread futex and clear-TID cleanup remain distinct.

execve gates VM ownership and borrowers, uses bounded user copies (16 entries per vector, 256-byte string bound, 4096 aggregate with terminators), authenticated acquisition and immutable ELF input. The existing loader builds the stack and auxiliary data. The admitted interpreter path now uses the authenticated spawn mapper with activation. The image installation changes the VM identity under the same PID. Surviving descriptors transfer and CLOEXEC handles close. Linux empty environment stays empty. Native inheritance is separate. Successful replacement returns through a fresh context. ENOENT and EFAULT preserve execution in the old image. Full late-loader rollback, all errno translations, dynamic replacement, auxiliary data and TLS across replacement remain unqualified. Existing runtime pinning and W^X checks apply.

## Linux x86-64 ABI evidence

Each rating covers only the named behavior. The Linux UAPI syscall numbers, local asm/unistd.h, installed strace decoding, compat-linux ABI constants and tests informed the profile. See linux.strace for raw and glibc differences.

| Interfaces | Rating | Boundary |
|---|---|---|
| getpid, getppid, gettid | NATIVE_VERIFIED | child and group identity |
| fork, clone | NATIVE_VERIFIED | raw fork, SIGCHLD with null child stack, separate raw thread fixture |
| clone3, vfork, execveat, waitid | UNSUPPORTED | no equivalent emulation |
| execve | NATIVE_VERIFIED | static secondary, PID, argv, explicit env, descriptor and early failures |
| wait4, exit | NATIVE_VERIFIED | normal 0, 1, 42, 127, 255, poll, block, repeated wait |
| exit_group | IMPLEMENTED | TGID path, no new successful group-kill test |
| set_tid_address, set_robust_list | PARTIAL | registration, robust owner-death semantics unqualified |
| get_robust_list, close_range | UNSUPPORTED | no admitted handler |
| pipe2, close, fcntl | NATIVE_VERIFIED | pipe2 flags zero, EOF, F_SETFD and F_GETFD on excluded descriptor |
| pipe, dup, dup2, dup3 | IMPLEMENTED | existing paths, no new guest proof for these variants |
| prlimit64 | HOSTED_VERIFIED | read-only self stack query |

glibc on this host tried clone3 then thread clone with TLS and TID publication. Its fork wrapper used CHILD_SETTID and CHILD_CLEARTID with SIGCHLD. These process flags require separate publication, copyout and teardown work. GNU launch also depends on loader mapping policy, stack query, TLS, robust-list registration and futex operations. The existing match-all untimed futex work does not imply timed wait compatibility.

## Qualification

The MIT fixtures in tools/helios-process are Linux-built x86-64 binaries. Static actors get GNU OSABI at build time before both executions. No guest patching. linux.json records hashes, output and exit. The early assembly build included a compiler-generated temporary filename. Its exact embedded thread ELF was extracted and rerun on Linux successfully. The integrated runner now uses direct assembler input and records its own hashes. The worker is launched by the parent on both systems.

| Cases | Proof |
|---|---|
| P01–P03, P05–P06 | child runs 100 clones, checks PID/TID/PPID, data, BSS and volatile stack separation, statuses, specific/any and ECHILD |
| P04, P10–P11 | failure tests missing image and bad pointer, child stdout close, delayed wait and EFAULT consumption. Sleep favors child-first but cannot force scheduling |
| P05–P07 | batch holds one child on pipe input for deterministic WNOHANG and collects its sibling, 25 pairs. No assertion about exact scheduler interleaving |
| P08–P09, P12–P14, P16 | launcher forks 50 times. Worker checks PID, argc, hello and MODE=child, verifies excluded FD 3 and writes OK on FD 4. Parent checks status 42 and EOF. Explicit environment verified, inherited environment not independently asserted |
| P15 | raw shared-VM thread identity, TID clearing, futex join in guest. GNU pthread TLS 32 joins then libc fork on host only |

Hosted results use the last passing run of each suite. Windows 22, Linux 39 (38 in combined run plus later concurrency test), ELF 18, IPC 210, kernel library 261, VFS server 118, FD 26, VFS registration 171, thread admission 12, sparse ledger 1. **878 passing test invocations and five MINIX fixture skips** across suites with overlapping code. No claim of 878 distinct scenarios. The combined hosted runner passed before the extra Linux test. Wait seed 0x5101 covers 10,000 decisions alternating 5,000 park-first and 5,000 completion-first rounds. Separate 1,000 paired completions use two hosted threads under a model mutex. Pending-state tests run 10,000 reservation/collision/retirement cycles. FD tests run 1,000 failure and sharing iterations. No 01B diagnostic harness available.

| Failure stage | Evidence and gap |
|---|---|
| PID, task, capacity, publication | Hosted pending collisions, cancellation, full table, parent disappearance, retention refusal and thread admission. Whole fork allocation fault sweep outstanding |
| VM, page tables, stack | Explicit unwind and existing ledger/allocator tests. No complete forced failure sequence in a live child copy |
| FD and VFS | Snapshot failure before adoption, shared offset, independent close, registration and both transfer endpoints tested. Ordinary orphan lifetime needs native stress |
| Acquisition and image | Native missing path and invalid pointer. Hosted ELF, GNU interpreter and stack validation. Invalid image, missing dependency and oversized vectors need end-to-end exec rollback tests |
| Exit | Both ordering models, ECHILD, invalid copyout, paired completions. No installed exhaustion or signal stress |

## Cloud native results

The diagnostic guest ran the SunlightOS x86-64 kernel, scheduler, init, random service, Ring 3 VFS and native-c runner with tmpfs. The actors ran as UID 1000. The archive contains the generated manifest, support logs and exact shell commands. For the primary runs the inputs were the staged g3 support assets, cases script, build 8 and release 5, followed by boot 14/15 and r5/r6. Cargo used native_c_guest,vfs_c2j3a_candidate and --cap-lints warn for 16 nightly deprecations, with debug sections removed from boot copies. Release retained symbols for analysis. Exact SHA-256 values are in kernels.txt. The binaries predate the later test-only change and demand-only diagnostics. The integrated single run separately rebuilt support assets from source. No installed guest was attached.

| Profile and log | CPUs | Kernel SHA-256 prefix | Cases | Created | wait4 PID / EFAULT | exec | pairs |
|---|---:|---|---:|---:|---:|---:|---:|
| dev optimized + debug info, boot14 | 1 | 391d52c1d361 | 10 | 402 | 400 / 2 | 100 | 50 |
| dev, boot15 | 2 | 391d52c1d361 | 10 | 402 | 400 / 2 | 100 | 50 |
| release, bootr5 | 1 | f7a47fba526e | 10 | 402 | 400 / 2 | 100 | 50 |
| release, bootr6 | 2 | f7a47fba526e | 10 | 402 | 400 / 2 | 100 | 50 |
| separate demand dev, boot17 | 2 | 2241b23f8001 | 10 | 402 | 400 / 2 | 100 | 50 |

Primary totals exclude boot17, the integrated single pass of ten cases and earlier attempts. Each of the four primary logs contains 414 scheduler reaps including 10 test actors and two raw threads, 402 preparation samples, 100 successful exec logs, exact Linux streams, no recorded registration refusals and a DONE marker. All four QEMU exits were 33. CPU 1 came online in both SMP boots. Fixture counts derive from successful checked loops and serial evidence. No claim that every child migrated between CPUs.

### What changed after failures

* Initial support builds hit the allocation-free random service link, obsolete nightly Step usage and kernel deprecations. Added a denying allocator for the no-heap service, disabled the unused dependency feature and used the diagnostic lint override. Hosted kernel tests bypass unrelated graphical assets.
* Boots 1–3 page-faulted around tick 100 before actor launch including UEFI. The registration and launch paths had large automatic objects. Bounded fallible lease vectors and boxed preparation removed the observed failure. Stack causation remains an inference.
* Boots 4–9 and r1 aborted the launcher after 2–19 replacements. Corrected wait completion ordering and prevented fresh retain delivery behind a blocked owner barrier. Boot10 passed on two CPUs. Boot11 and r2 still stopped after 19 replacements. Inspection found destination retirement could outrun a transfer. Fencing both ends and testing both identities fixed the reproducer. Boot12 had no serial completion. Boot13, r3 and r4 passed before final instrumentation. Fixture retries are bounded at eight attempts on EAGAIN with 20 ms sleeps.
* Boot16 completed 100 sparse children and failed the raw frame assertion (647 to 651). Boot17 records main stack PTEs for each resident support PID at every checkpoint. VFS PID 3 grew from 35 to 39 pages. Other support stacks held at four each. Raw totals were 647 once and 651 at the remaining 19 checkpoints. The demand-only diagnostic subtracts only present support stack leaves with matching owner and generation, leaving 600 each time. The raw series stays visible. Sparse child reclamation reports eight frames and eight table pages versus 516 and eight for the standard child.

### Accounting and timing

Standard snapshots returned to 2648 private frames, 34 page-table frames, zero file data frames, zero service description rows and references, five names and four live support tasks. No pending child records, deferred exit flags, pending calls or futex waiters at these snapshots. Scheduler storage went from four to seven slots. Occupied heap grew from about 236–241 kB to 2,865,216 bytes after the first multi-child case and ended at 2,865,088 on each primary run. Retained capacity and the 128-byte variation are not fully attributed. No sustained growth seen in the second pass. This does not close the independent 512-byte discrepancy. Per-phase requested bytes, all VFS worker references, timer registrations, mapping metadata and service-private usage were not measured. See runs.json for the full checkpoint series.

TCG guest clock milliseconds, median / nearest-rank p95 / max. Preparation includes FD snapshot, task and VM preparation before publication. Replacement measures the loader call, excluding acquisition and post-install retirement. Concurrent builds and TCG scheduling affect these values. No bare-metal or competitive inference. Separate wait wakeup, FD transfer and reclamation latencies remain unmeasured.

| Boot | Preparation n=402 | Replacement n=100 |
|---|---|---|
| 14 | 3.87 / 12.64 / 107.38 | 4.99 / 17.36 / 30.09 |
| 15 | 4.81 / 26.57 / 144.00 | 6.31 / 17.00 / 59.17 |
| r5 | 3.54 / 50.41 / 287.89 | 4.64 / 68.75 / 407.94 |
| r6 | 4.83 / 55.45 / 544.37 | 12.49 / 81.23 / 296.58 |

### Stack budget

tools/check_syscall_stack_abi.py passed emitted code and negative controls for both primary profiles. The evidence stack script estimates fixed pushes and immediate RSP subtraction from symbol prologues. It cannot certify inlining, dynamic probe loops or transitive maxima. Entry reserves up to 407 bytes including 256 headroom, alignment, saved registers and call. A selected nested dev path adds dispatch 344, linux_fork 584, prepare 5032, copy_vm 488, and 24 return bytes for 6879 before deeper helpers. Release corresponding values 1384, 696, 5032 and 344 yield 7887. Dev wait4 104, exec wrapper 5096, ordinary stage 568. Dev Runtime::register fell from 13624 to 6984 and sys_spawn from 10824 to 6280 in this line of work. The native 32768-byte task stack is unchanged. No equivalence claim to the missing 01B aggregate measurements of 34008 to 12920 or 24864 to 12144. Full nested-path proof remains open.

## Application qualification order

No listed application was executed. Each row inherits the restricted process, signal and FD boundaries above. Package dependencies and test in this order.

| Order / target | Now demonstrated | Remaining dependencies |
|---|---|---|
| 1 Generic launcher / worker | Static fork, exec, pipe, wait | libc spawn profiles, SIGCHLD, general inherited files, runtime closure |
| 2 Shell pipelines | Basic pipe, EOF, wait-any | dup/redirection across exec, job control, process groups, signal handling, shell runtime |
| 3 Development tools | Independent children and status | toolchain libraries, file-backed mappings, close_range, polling, cancellation |
| 4 Python subprocess | Worker protocol | Python runtime and modules, libc spawn/vfork, signal restoration, pass_fds, selector and socket checks |
| 5 PHP CLI | Static launcher primitives | PHP libraries/extensions, full file APIs, stream polling and signal behavior |
| 6 nginx master/workers | Multiple children | listener inheritance, shared memory, epoll, timers, reload/reap signals, libc and TLS libraries |
| 7 PHP-FPM | Status and basic IPC | pool supervision, FastCGI sockets, event loop, shared state, credentials and signals |
| 8 Apache prefork | Private VM and wait | APR/modules, shared scoreboard, socket inheritance, polling and graceful restart |
| 9 Apache worker | Raw thread join | threaded parent semantics, synchronization, APR, listeners, event and signal coordination |
| 10 Geekbench Linux launcher prerequisites | Generic static worker handoff only | actual libc flags, dynamic dependency admission, topology, signals, resource queries and applicable IPC. No proprietary execution |

## Continuation and handoff

From a configured checkout with the Rust target, GNU build tools, QEMU, Limine and xorriso available, run

```sh
./tools/run.sh --linux-process-01 dry-run
./tools/run.sh --linux-process-01 all
```

Individual modes are preflight, fixtures, hosted, build, single, multi and optimized. The integrated preflight, fixtures, hosted and single commands ran here. The combined all command and its fresh isolated release mode were not run together. The latter enables cpu_accounting_diag in the stock harness. Evidence lands in target/helios-process/run.*/. The installed-verify mode requires SUNLIGHT_VM_DIR, LINUX_PROCESS_MANIFEST relative to it, and independently known LINUX_PROCESS_MANIFEST_SHA256. It checks the supplied file, dev disk presence and invokes the repository version and verify commands. Use only a separately identified disposable installed DevVM. This is not a full installed payload attestation or workload driver.

After verifying the installed build and fixture hashes, a future installed adapter must repeat the same checked groups for 1200 seconds each at 4096 and 1024 MiB, retaining each checkpoint. At 640 MiB force controlled admission refusal, drain, then require a fresh 42/reap cycle. No automatic VM mutation, deployment or installation is included. These stages remain NOT_RUN.

The incremental Git bundle and gzip mailbox both require the d44a69721 baseline. They contain every commit on this engineering branch. Neither contains the unavailable e8aeb0317 prerequisite. Preserve any local 01B history separately.

```sh
git cat-file -e d44a697219166160f7b697d663bc2a320038e68c^{commit}
git bundle verify linux-process-01.bundle
git fetch ./linux-process-01.bundle refs/heads/linux-process-01:refs/heads/review-linux-process-01
git log --oneline d44a69721..review-linux-process-01
# Alternative in a new branch at d44a69721
gzip -dc linux-process-01.mbox.gz | git am
```

Next milestone should reconcile 01B, prove stack and requested-heap accounting, inject per-frame rollback faults and qualify glibc child-TID publication with regular file inheritance before application packaging.

## Acceptance gates

| ID | Gate | Result | Scope |
|---|---|---|---|
| 01 | Source provenance | PARTIAL | d44a69721 verified, e8aeb0317 missing |
| 02 | HELIOS-STACK-01B preservation | BLOCKED | Reconcile unavailable source and diagnostics |
| 03 | Cloud resource assessment | PASS | See cap and cap-final |
| 04 | Lifecycle architecture | PASS | Bounded eager private copy |
| 05 | Independent creation | PASS | Raw fork and clone SIGCHLD with null stack |
| 06 | Parent and child identity | PASS | Distinct PID, TID and parent checks |
| 07 | Private memory | PASS | Stack, data and BSS |
| 08 | Status propagation | PASS | Five normal codes |
| 09 | Blocking wait | PASS | Specific and any |
| 10 | Nonblocking wait | PASS | Pipe-gated WNOHANG |
| 11 | Exactly-once reaping | PASS | ECHILD and copyout fault |
| 12 | Execution replacement | PASS | Static worker only |
| 13 | Argument and environment | PASS | Explicit vector and PID checks |
| 14 | Descriptor inheritance | PARTIAL | Streams and pipes, general files pending |
| 15 | Pipe communication | PASS | OK, EOF and CLOEXEC |
| 16 | Failure rollback | PARTIAL | Full PMM and late exec fault sweeps outstanding |
| 17 | Kernel stack budget | PARTIAL | ABI passes, incomplete nested bounds |
| 18 | Hosted regression | PARTIAL | Selected suites passed with five skips and no 01B suite |
| 19 | Native compilation | PASS | Diagnostic dev and release with lint override |
| 20 | QEMU single CPU | PASS | boot14 and bootr5 |
| 21 | QEMU multi CPU | PASS | boot15 and bootr6 |
| 22 | Optimized execution | PASS | Release one and two CPUs |
| 23 | Repeated settlement | PARTIAL | Stable warm frames, cold heap attribution open |
| 24 | Thread lifecycle | PARTIAL | Raw thread in guest, GNU pthread only on host |
| 25 | Installed runner readiness | PARTIAL | Prechecks and disposable runner, installed endurance adapter pending |
| 26 | Installed DevVM | NOT_RUN | No installed target used |
