# HELIOS-STACK-01 · Process and thread stacks

**PARTIAL** · Native and GNU main stacks passed. One native creation failure, a GNU pthread failure and a 512-byte heap difference keep lifecycle qualification open. [Qualification matrix](#qualification-matrix)
[Decisions and measurements](HELIOS-STACK-01-results.json) · [Evidence](helios-stack-01-evidence/SHA256SUMS) · [00](GEEKBENCH-00.md) · [01](GEEKBENCH-01.md) · [01A](GEEKBENCH-01A.md) · [01B](GEEKBENCH-01B.md)

## Architecture and ownership

After the generation 16 build bc825f7f9, 9dfd18391 changed observation tooling and 8b3a6113e recorded evidence. Neither changed VM behavior. Follow the [ownership inventory](ownership-boundaries.md) and [original native stack contract](../memory/demand-backed-main-user-stacks.md).

```mermaid
flowchart TD
    A[Boot or spawn 39 or supported exec 31] --> B[Private address space and ELF plan]
    B --> C[Stack reservation and seed]
    C --> D[Boot RSP or System V tables and saved context]
    D --> E[Commit descriptors and schedule leader]
    E --> F[Ring 3 execution]
    F --> G[Nonpresent user data fault or checked user copy]
    G --> H[Check VM and stack region then install private NX leaf]
    H --> F
    F --> I[Runtime maps worker stack and TLS]
    I --> J[Native spawn or supported Linux clone]
    J --> K[Borrower runs with separate kernel stack]
    K --> L[Exit and scheduler retirement]
    L --> M[Join and runtime unmap]
    M --> F
    F --> N[Group exit and final close]
    N --> O[Last VM user retires and page tables release]
    B --> P[Abort unpublished VM or restore old image]
    C --> P
    D --> P
```

| Path and source | Reservation and initial physical policy | Execution and settlement |
|---|---|---|
| [Kernel task](../../kernel/src/process/mod.rs), [scheduler](../../kernel/src/sched/mod.rs) | 32 KiB zeroed heap box per task, fixed, no independent guard in this allocation. Static per-core idle stacks are separate. | Saved continuation and trusted syscall entry stay live through outgoing pin retirement. Reuse heap capacity after release. |
| [Boot](../../kernel/src/main.rs), [native and Linux ELF](../../kernel/src/process/spawn.rs) | Alpha demand_main_stack reserves 512 usable 4 KiB pages plus two unmapped 4 KiB guards. Boot seeds four pages with original top RSP. ELF seeds at least four. Compatibility feature-off maps 512 immediately with no separate ledger guards. | Main stack belongs to the VM owner through exit or successful replacement. SSH shell is another native leader. Repeated commands may deepen its resident stack. |
| [Native worker](../../sunlight-libc/src/thread.rs), [pthread](../../sunlight-libc/src/pthread.rs) | mmap base 0x1000000000, shared advancing cursor. Default 2 MiB eager RW/NX plus separate TLS. Explicit Rust sizes round up from one byte to at least one page, reject zero and overflow. No general fixed maximum beyond placement, ledger, tracking and memory admission. | NO_MERGE preserves mapping boundaries without adding a guard. Top minus 32 aligned down to 16 carries function and argument. TLS preparation sets up the TCB. Syscalls 22/158 publish borrowers. The trampoline aligns before CALL. |
| [Linux worker](../../compat-linux/src/clone.rs), [dispatch](../../kernel/src/arch/x86_64/syscall.rs) | Runtime chooses size, guard, TLS and writable endpoint. MAP_STACK advice supplies no guard. Eligible anonymous nonfixed Linux mappings can fault in pages. RWX remains denied. | sys_linux_clone validates shared thread flags, stack minus eight, TLS and TID locations. Runtime owns join and caching. No clone3 equivalence. |
| [PE](../../compat-windows/src/loader.rs) | Native loader leader, then separate 64 KiB eager native mapping with startup pair at top minus 16. | Wait before unmap, group cleanup on wait failure. No general PE reserve, commit, TEB or guard exception emulation. |

### Lifecycle and bounds

1. [Spawn](../../kernel/src/process/spawn.rs) selects personality before build. The VFS snapshot and sibling interpreter still feed the same ELF mapper. Exec retains its prior VM through preparation.
2. [Layout](../../kernel/src/process/layout.rs) fixes the usable interval at [0x7fffffdff000, 0x7ffffffff000). Two MiB is historical policy after a 512 KiB service stack overflow. The page size and canonical addresses are platform constraints. The [ledger](../../kernel/src/process/region.rs) preflights collisions with SYSTEM and OWNER_MANAGED. Guards have NONE and NO_MERGE. Three records share the existing 16 KiB record budget, minimum eight slots then doubling, 16 pending insertions.
3. [Seed sizing](../../kernel/src/process/stack.rs) includes 16 random bytes, NUL-terminated arguments, environment and optional executable path, eight-byte rounding, argc and terminated tables, actual auxiliary pairs plus RANDOM, NULL and conditional EXECFN, 16-byte alignment and 128 bytes of red-zone slack. Reject overflow or inadequate capacity. Prepare both leaf-table paths, sanitize and map PID-owned frames. A reservation guarantees no future PMM supply.
4. The writer copies via the unpublished image, uses entropy or fails, and places argc at aligned RSP. Linux gets PHDR, PHENT, PHNUM, PAGESZ, ENTRY, real/effective UID and GID from the task, SECURE zero for this non-elevating path and BASE for handoff. GNU entry clears RDX for the absent kernel finalizer. Native and marked ports retain envp in RDX. The interpreter gets its own RIP, application metadata and runtime TLS responsibility through arch_prctl. No invented hardware capabilities.
5. Publish only after context and inheritance succeed. Failed mappings roll back the installed prefix or discard the unpublished VM. Restore prior exec state on rejection. [Thread admission](../../kernel/src/process/thread_admission.rs) bounds workers at 32 per VM and 96 globally, reserves 2 MiB of heap headroom and caps task slots at 512, inherited bytes at 16 KiB, environment entries at 128 and capabilities at 256. The C bridge admits 64 outstanding controls. Failures unwind stack and TLS.
6. Ordinary execution shares the address space across borrowers. Physical accounting follows the leader. No separate private VM for a worker.
7. [Fault handling](../../kernel/src/arch/x86_64/interrupts.rs) accepts user nonpresent data errors 4 or 6, checks CR3 and owner identity, then locks PMM under scheduler serialization. [Checked copies](../../kernel/src/memory/user.rs) can populate the same leaves. Check exact interval, kind, policy, owner and generation. [Leaf installation](../../kernel/src/process/address_space.rs) requires an empty slot. Duplicate valid leaves incur no charge. Flush locally on fault. Sparse touches may skip pages. Guards reject growth but cannot catch a jump over a guard. No grow-down beyond the floor, no stack decommit or main-stack swap. Allocation failure leaves that page absent, returning a copy error or taking the terminal user fault path. Earlier commitments survive until teardown.
8. Worker completion publishes its result and wakes joiners. [Native join](../../sunlight-libc/src/pthread.rs) waits for kernel quiescence via 156. Group exit and final close remain distinct.
9. Join unmaps stack and TLS after reap. Detached controls use later collection. A bare alloc-only handle has no automatic join. Shared VM retirement covers outstanding mappings. Unmap does not rewind the bump cursor.
10. [Reap](../../kernel/src/sched/mod.rs) releases private leaves, tables and retired task resources after borrowers and pins settle. Compare task, open descriptor, PMM, heap, queue and snapshot boundaries. Reusable slots are distinct from live mappings.

## Alternatives and corrections

| Option | VA, physical cost, growth and protection | Ownership, ABI, settlement and complexity |
|---|---|---|
| A · extend existing demand path, selected | 2 MiB plus 8 KiB guards, 16 KiB minimum to 2 MiB sparse commitment | One VM owner, shared fault and release contract. Small seed change for GNU, same native and PE worker paths. |
| B · explicit reserve and commit records | Same reservation and leaves, extra mutable records for sparse holes | Ledger and PTEs already encode this. Additional rollback and synchronization on every fault would duplicate state. |
| C · personality-specific sizes | Larger Linux window would need more table paths, new collision checks and TLS placement review | Retain runtime-specific worker policies. No evidence that an 8 MiB initial stack is needed. A different hard limit also needs exec, layout and resource-query changes. |
| D · retain eager Linux | 2 MiB physically committed immediately, no explicit guard pair on eager path | Simplest lifecycle, high fixed cost for tiny PIEs. Would leave the measured overhead. |

All options can preserve NX, task-owned kernel stacks and EEVDF. None implements Windows guard exceptions or glibc thread lifecycle. A reuses the explicit separation in B and preserves the ownership distinctions in C.

Generation 16 reported Linux syscall 302 unsupported and the stack fixture printed "stack limit unavailable". [Translation](../../compat-linux/src/lib.rs) omitted both queries. The Linux-only dispatch now copies two identical 64-bit values from USER_STACK_SIZE for getrlimit(3, out) and prlimit64(0, 3, NULL, out) with non-null output. Other forms including writes, other resources and remote targets return ENOSYS. Checked copy handles invalid non-null pointers. No mutable limits or Linux exec argument-limit equivalence. This can change pthread defaults. [Linux limits](https://man7.org/linux/man-pages/man2/getrlimit.2.html) and [NPTL defaults](https://man7.org/linux/man-pages/man3/pthread_create.3.html) distinguish initial process policy from subsequent explicitly sized threads.

Generation 16 excluded every Linux image from demand mapping. Native sizing omitted Linux-only startup data. Compute after auxv selection and use the same guarded region on Alpha. Hosted checks cover path crossing a page boundary, environment, overflow and query rejection. The native C build also needed its stale local lock refreshed and the existing libc global allocator enabled. No alternate allocator or new external dependency.

## Worker evidence and future qualification

[Vendor inspection](helios-stack-01-evidence/vendor.txt) compares all five originals in /tmp/gb00/Geekbench-6.7.3-Linux with [00 hashes](geekbench-00-evidence/files.sha256). Only sha256sum, readelf, the hosted byte planner and selected lines from the prior help and sysinfo traces were used. [Hosted plans](helios-stack-01-evidence/plans.txt) put all three within the file and GNU windows. The launcher is RW stack, the AVX2 and x86_64 workers are RWE. Each GNU_STACK has zero file and memory sizes and alignment 16. No numeric reservation or proven need to execute stack instructions follows. PT_TLS zero-fill sizes are 16, 96 and 96 bytes respectively.

The launcher and selected AVX2 worker reached resource queries under Linux. Soft 8 MiB and hard unlimited describe host policy. During help the selected worker requested 8,392,704 bytes private anonymous RWX MAP_STACK, installed a 4 KiB MADV_GUARD_INSTALL guard, then supplied clone3 with 0x7fff00 stack_size and TLS. No comparable runtime evidence for the alternate worker. Initial backing, high-water use, exact GNU initialization and application frame depths, individual benchmark thread counts and maximum actual growth remain **UNVERIFIED**. Neither executable size nor successful mapping measures these. Helios NX, guard advice support and thread ABI constraints remain independent. Do not enable RWX to force startup.

The snapshot and DSO ownership analysis in [01B](GEEKBENCH-01B.md) still applies. No changes to acquisition, image windows, 4 KiB chunk reuse, RELRO, interpreter binding or library reopening. The standard self query does not supply the observed 8 MiB NPTL default. Worker-sized GNU load tests exercise bytes and mapping, never proprietary code. Launcher process creation, dynamic execve and wait4, full worker startup, authoritative system information, licensed deployment and SIMD remain independent blockers.

### First public result checklist

- Pin 6.7.3 and recheck all unchanged official files. Establish explicit permission for deployment, CPU execution and publication separately. Record build, payload hashes, physical hardware, firmware, virtualization, CPU exposure and RAM.
- Demonstrate required Linux ABI including process, thread, stack and runtime identity behavior, correct extended-state preservation and accurate OS and hardware reporting. Only then consider authorized diagnostics.
- The [official browser index](https://browser.geekbench.com/v6/cpu/) groups results by platform and a [Linux result](https://browser.geekbench.com/v6/cpu/18728734) has an Operating System field. Public presentation does not establish how the Linux binary and service will classify Helios. Ask [Primate Labs support](https://www.primatelabs.com/contact/) to confirm a supported truthful SunlightOS label and submission eligibility before publication. No identity substitution or record editing.
- Independently qualify network and TLS, obtain benchmark authorization, observe correct completion, then use the official submission workflow with authorization. Verify the public URL and retain provenance. A public result grants no platform certification. Keep version 7 and matched Arch comparisons separate.

## Reproduction

Use the repository root. The [MIT fixture](../../tools/helios-dynamic-elf/gnu/stack.c) and [recipe](../../tools/helios-dynamic-elf/gnu/stack.sh) build two GNU PIEs and two native C binaries. Run bash tools/helios-dynamic-elf/gnu/stack.sh after preparing the native std toolchain. The Linux runner invokes only the GNU pair. Each recursive level writes and verifies 16 KiB across unwind. Default 16 levels, L selects 96. Each worker uses eight levels and checks a private TLS tag and join value. Counts indicate workers created before joining, without a barrier proving simultaneous residency. The fixtures use baseline instructions. No payloads shipped here.

[Reference host](helios-stack-01-evidence/host.txt) has Ubuntu 24.04 os-release and Manjaro release/package evidence, 7.2.4-1-cachyos, GCC 16.2.1, GNU ld 2.47 and glibc 2.44. The final two host lines give soft and hard limits in KiB. No Arch comparison. [Reference output](helios-stack-01-evidence/linux.txt) gives wait status, elapsed ns and process maximum RSS in KiB. [Existing controls](helios-stack-01-evidence/gnu-linux.txt) use qualify.sh and previously built GNU assets. Preserve the installed entry hash from 01B separately. [Fixture hashes](helios-stack-01-evidence/stack.sha256) include the interpreter and libc.

### Verification environment

Only the stopped .sunterm-02-vm generation 16 installation was selected. The daily VM was running separately. No changes there, to VMware or to historical images. Set SUNLIGHT_VM_DIR to the absolute isolated directory. Use tools/vm/dev.sh status, build, deploy, start --headless, verify, version, interactive ssh and stop. Change memory only while stopped with tools/vm.sh config dev --memory N. No ISO build. Offline mcopy added the local Stack.sunapp test directory to Home at offset 1 MiB. The [overlap probe](../../tools/helios-dynamic-elf/gnu/overlap.c) was added after the 4 GiB run. These are private qualification fixtures without repository publication or installer credit.

- [Initial installation](helios-stack-01-evidence/before.json) 8e5d2848-c29e-48b4-85e2-861406ec1b15, VM 027e2ea7-2a55-44ae-a3a2-34141f9a19cc. The first generation 16 SSH verification timed out during boot. [Retry](helios-stack-01-evidence/base.verify2) confirmed the same running VM. [Baseline](helios-stack-01-evidence/base.version) and [candidate](helios-stack-01-evidence/run.version) include expected, installed and live identities.
- [Launch](helios-stack-01-evidence/run.launch) QEMU 11.2.0 Q35 UEFI, TCG max, two vCPUs, IDE disk.qcow2 16 GiB, VirtIO Home 966353ea-2dde-4302-8dd8-046ffbbc8b2c and State. Existing user networking with loopback SSH port 22953 for the user PTY. No external workload required. Host had 162 GiB available. cpufeat reports AVX/AVX2 and XSAVE, no OSXSAVE or XCR0 AVX. No YMM admission.
- Clean Alpha SSH generation 17 **bd41b05d8d6d87366097a8fa884f23f20cdf1784**. Kernel SHA-256 7f97f15dd0c5178984472b1d99d866cf03b45ddb76cb6b218e0e7a3a4a409623. Resources 815f07bb25c960b5748cdf9420a67e2b7d9cb53de9d431da11a1e87bd9903172. Later commits add only observation tooling, the extra fixture and documentation.
- [Build](helios-stack-01-evidence/build.txt) includes the offline ordinary kernel check. Run bash tools/helios-dynamic-elf/gnu/tests.sh for [410 passed, six ignored](helios-stack-01-evidence/tests.txt) including eight resolver tests. cargo test --offline --target x86_64-unknown-linux-gnu --lib -p PACKAGE gave [261 overlapping kernel](helios-stack-01-evidence/sunlight-kernel.txt), [seven compat-windows](helios-stack-01-evidence/compat-windows.txt) and [five sunlight-libc with the thread filter](helios-stack-01-evidence/sunlight-libc.txt). [Thread admission](helios-stack-01-evidence/admission.txt) via tools/threading_t2_host.py passed 12. [Ledger](helios-stack-01-evidence/ledger.txt) via rustc --edition=2021 --test tools/tests/main_stack_ledger.rs passed. The original boot fault fixture was not rerun. [Prior checksums](helios-stack-01-evidence/prior.txt) matched 195 entries. Counts are separate.
- Decompress the selected serial lines and raw script PTYs with gzip -dk. Run [observations.py](../../tools/helios-dynamic-elf/gnu/observations.py) with --stacks on .serial or --shell on .pty alongside .time. [Stacks](helios-stack-01-evidence/stacks.json) groups events by PID within a boot and then by outcome. A null seed denotes missing seed telemetry, including borrowers and generation 16. A null exit includes abnormal termination. [Commands and output](helios-stack-01-evidence/shell.json) count response lines between foreground markers. Times are host packet intervals including PTY effects, with no resolution within a packet. Labels base/run/one/tight/cold mean generation 16 at 4096 MiB, then generation 17 at 4096/1024/640/4096. Mixed and second are subsets, never additional launches.

## Physical evidence

[Hosted type sizes](helios-stack-01-evidence/layout.txt) from -Zprint-type-sizes on the ledger test give 32 bytes per stored record, 40 bytes decoded (also logged by the guest), 816 bytes for the ledger itself. Three records use 96 logical bytes versus one at 32. No fixed 64-byte heap charge follows because vector capacity grows in blocks. Guards reserve 8,192 bytes with zero payload. All measured fixture leaders seeded four pages, 16,384 bytes. Growth counts only successful new leaves. Since main leaves remain until VM retirement, the seed plus events measures the committed peak, not touched-byte depth or process RSS.

| 4 GiB application | Generation 16 stack pages | Generation 17 seed + added | Total private frames reaped before → after | Tables before → after |
|---|---:|---:|---:|---:|
| GNU 256 KiB | 512 | 4 + 61 | 1167 → 720 | 15 → 15 |
| GNU 1536 KiB | 512 | 4 + 382 | 1167 → 1041 | 15 → 15 |
| Native 256 KiB | 65 | 4 + 61 | 73 → 73 | 10 → 10 |
| Native 1536 KiB | 385 | 4 + 381 | 393 → 393 | 10 → 10 |
| Native pthread leader | 4 | 4 + 0 | 270 → 270 | 10 → 10 |
| Small GNU hello | 512 | 4 + 0 | 1167 → 659 | 15 → 15 |
| Worker-sized GNU | 512 | 4 + 0 | 23537 → 23029 | 58 → 58 |

First five rows repeat the exact seven-command batch. Generation 16 seeds use the known policy plus actual growth and reap deltas, with no independent seed event. Last two baseline rows use [01B](geekbench-01b-evidence/run.serial). Generation 17 saves 508 initial pages per small GNU process. The large GNU computation peaks at 1,581,056 bytes. The local payload alone is 1,572,864 bytes. No 8 MiB main-stack claim.

[Comparison](helios-stack-01-evidence/comparison.json) uses the first 16,160-byte VFS allocation through PID 46 shell reap. Guest sampled peak used 271,044,608 → 268,193,792 bytes, sampled heap 5,136,288 → 4,923,400, largest EXEC heap checkpoint 5,199,608 both. After the batch with SSH live both held 263,872,512 used, 73,932,800 private, heap 4,935,440. Host batch intervals 6.239 → 3.919 s. Two GNU map observations had median 2.265 → 0.915 ms. Sampling missed short launches and workloads differ in timing. There is no continuous kernel heap high-water counter here, individual end-to-end startup timing or per-process peak RSS. No speed claim. For threaded rows the original sequential observer may encounter a same-name borrower first. Use the PID-based stack report for settlement.

### Repetition and endurance

| Metric | 4 GiB mixed | 1 GiB second |
|---|---:|---:|
| Continuous seconds | 1577.212235 | 1248.743729 |
| Native local / GNU hello | 140 / 140 | 120 / 120 |
| GNU 256 / 1536 KiB | 140 / 140 | 120 / 120 |
| Large executable | 14 | 12 |
| Successful eight-worker batches | 139/140 | 120/120 |
| Workers created and reaped | 1119 | 960 |
| Successful joined results | 1112 | 960 |
| Snapshot allocations / unmaps | 1148 / 1148 | 984 / 984 |
| Peak sampled used / private | 361664512 / 169791488 | 361459712 / 169791488 |
| Peak sampled heap / largest EXEC checkpoint | 5694984 / 5725496 | 5803176 / 5797176 |
| Peak sampled tasks | 44 | 50 |
| Pre / post heap | 5368768 / 5369280 | 5440448 / 5440960 |

[First run](helios-stack-01-evidence/mixed.serial.gz) used fast workers. PID 1513 exited 3 at pthread_create after seven workers exited 0. No eighth worker published. Stack and TLS mmap succeeded, the rejected pair was unmapped, and owner teardown reclaimed 3868 frames (270 + 7 × 514) and 17 tables. No error number or admission-stage witness exists in this fixture. Treat as unexpected, with no attribution to a specific allocator or VFS race. Subsequent batches recovered. Keep this failure even though the run exceeded 15 minutes.

[Second run](helios-stack-01-evidence/second.serial.gz) held a mutex through creation so all successful workers were live before joining. The control checks TLS and local data, reports errors and joins partial batches. The guest monotonic clock measured 160–310 ms per eight creations including scheduling, median 170 ms. The focused 1/4/8 batches took 20/80/170 ms. Each successful eight-worker leader unmaps eight 512-page stacks and eight two-page TLS areas. Across the unmaps PMM also returned eight table pages. The 16 MiB stack payload belongs to one VM. Borrowers reap zero private VM frames. Each overlap leader reaped 283 frames and ten tables. This variant passed independently. It does not erase the fast-worker failure.

Both boundaries had 41 tasks, 117 descriptors, one session, 264,052,736 used, 73,932,800 private and 1,716,224 page-table bytes. Pending and deferred counts fluctuate with the active SSH session. At matched idle samples they were two each, with zero replies, receipts and grants. Reaped test tasks had zero open descriptors. Each run ended 512 heap bytes above its starting sample. A short repeat at 1 GiB retained the same level. No growth proportional to stack pages and no new reclaim queue allocation in either timed interval. The 512 bytes remain **unattributed**. Preserve prior 4,088 reusable queue bytes, 20,480 for two retained descriptor tables and the interactive shell's two private pages separately. The overlapping fixture increased reusable task slots to 51 versus 44 before the timed sections. After SSH exit both boots returned to 40 tasks, 114 descriptors, 72,228,864 private bytes and 1,667,072 table bytes. No direct full DSO reference census.

### Other gates

- GNU static glibc, entry, hello, 2 MiB-aligned PIE, shared, TLS, BSS and argv/environment/auxv checks all printed GNU startup OK and exited zero. Graph/reload, bigshared and 91,643,512-byte worker-sized image succeeded. The PE loader and borrower returned 42 on all 25 runs, with 25 stack releases.
- [Linux 8 MiB](helios-stack-01-evidence/linux-threads.txt) and [2 MiB soft limit](helios-stack-01-evidence/linux-2m.txt) traces of ./threads 4 passed. The latter requested four 2,101,248-byte RW stack maps. Helios saw four matching sizes and unsupported syscall 435, then workers 89–92 exited zero. glibc printed a futex error and leader 88 terminated with general protection status 139 after unsupported tgkill. It reaped 2231 frames and 19 tables. Linux used WAIT_BITSET with CLOCK_REALTIME. sys_linux_futex accepts WAIT/WAKE with optional PRIVATE and rejects this combination. The guest trace does not decode that specific failing op. MADV_GUARD_INSTALL is outside [supported advice](../../compat-linux/src/madvise.rs). Keep join and runtime guards open.
- [640 MiB](helios-stack-01-evidence/tight.serial.gz) passed both process depths, both 1/4/8 worker fixtures, and the 32 MiB control. Two large acquisitions returned Capacity (shell 126), each released its snapshot. A subsequent large stack returned zero. All 18 snapshots settled. 512 MiB was not rerun after the prior pre-kernel Limine failure.
- [Desktop](helios-stack-01-evidence/desktop.txt) on the restored cold boot reached SHELL_READY and graphical F2. Run opened the [matching Terminal](helios-stack-01-evidence/terminal.version). [Native shell, musl hello-linux and btop version](helios-stack-01-evidence/commands.png) exited normally. Ctrl+Shift+4 selected [SSH by mistake](helios-stack-01-evidence/profiles.png), whose backend failed to start. Closed that tab and opened [Prism](helios-stack-01-evidence/prism.png) with Ctrl+Shift+2. Exit/Ctrl+W and Ctrl+D/Ctrl+W detached the window, returned all 16 PTYs and reaped Terminal. No graphical activation of the SSH user's GNU bundle, interactive btop workload or new Qalculate qualification.
- [Cold identity](helios-stack-01-evidence/cold.version) matched after offline checks. Native and GNU 1536 KiB, fast and overlapping eight-worker batches and hello passed. One host ACPI button request drained Desktop and storage with zero descriptions and refs before S5. [Stopped](helios-stack-01-evidence/cold.stopped) at 4096 MiB. After each candidate stop qemu-img check found no errors. fsck.fat -n on the 254 MiB Home partition at 1 MiB and State returned zero with existing free-cluster and backup notices. [Readback](helios-stack-01-evidence/cold.readback) matched all 44 hashes after FAT case normalization. No system partition fsck, repair, power loss or crash consistency claim.

## Qualification matrix

| Gate | Decision | Scope |
|---|---|---|
| Existing stack architecture audit | PASS | Source and installed routes |
| Existing stack limits | PASS | Policy, ABI and historical limits distinguished |
| Worker stack requirements | PARTIAL | Static metadata and prior trace, consumption unverified |
| Selected stack architecture | PASS | A, shared mechanism and distinct runtime ownership |
| Reserved versus committed memory | PASS | Exact guest main-stack seed and new leaves |
| Existing guard protections | PASS | Alpha reservation preserved, ledger test, no new negative guest probes |
| Existing NX policy | PASS | Unchanged PTE and W^X checks, no executable-stack grant |
| Native process stack | PASS | Both recursive workloads, exit and reap |
| GNU initial process stack | PASS | PIE, static, tables, TLS and interpreter |
| Supported stack growth | PASS | Sparse demand inside existing window |
| Larger stack fixture | PASS | 1536 KiB native and GNU |
| Native thread stack ownership | PASS | Distinct mappings and TLS, borrower reap, owner releases |
| Linux thread stack readiness | BLOCKED | glibc join failure and guard semantics |
| GNU pthread control | FAIL | Four workers exited, leader 139 |
| Memory-constrained admission | PASS | Clean 640 MiB capacity refusals with recovery |
| Stack resource settlement | PARTIAL | Frames, reaps and snapshots balanced, 512 bytes unresolved |
| Repeated process lifecycle | PASS | Both non-threaded sequences with matched output and reap |
| Repeated thread lifecycle | FAIL | One fast-worker creation failure |
| Focused endurance | PARTIAL | 4 GiB FAIL, 1 GiB overlap workload passed, heap delta open |
| Existing GNU PIE regression | PASS | Startup, alignment, TLS, shared, graph and reload |
| Worker-sized executable regression | PASS | 4 and 1 GiB |
| Existing PE regression | PASS | 25 loader and borrower exits |
| Graphical Terminal | PARTIAL | Native, musl, btop version, Prism and PTY teardown, no graphical GNU bundle |
| Qalculate | NOT_RUN | No qualified bundle in this installation known to the campaign |
| Additional native dynamic apps | NOT_RUN | No additional qualified input |
| Independent integrity verification | PASS | Offline image and FAT checks, hashes, cold boot, applications and S5 |
| Geekbench worker stack readiness | BLOCKED | RWX, guards, runtime threads and unknown use |
| Native Geekbench diagnostics | BLOCKED | Technical and licensed deployment prerequisites |
| Native Geekbench CPU benchmark | NOT_RUN | Outside authorization |
| Public submission | NOT_RUN | No submission attempted |

## Admission and next milestone

**Overall PARTIAL.** Process stack architecture, demand-backed behavior and GNU/Linux initial stack PASS for the measured window. Stack protection preserved. Reserved and committed accounting PASS for main-stack payload and PARTIAL overall because of kernel heap attribution and missing per-process peaks. Native thread lifecycle and aggregate resource settlement PARTIAL. GNU runtime-managed thread stacks and Geekbench workers BLOCKED. Runtime dependency identity remains PARTIAL. Linux process lifecycle and extended SIMD state remain independent, unqualified work.

Prioritize **HELIOS-STACK-01A**. Capture the precise failed thread admission stage and errno on the fast path, distinguish live allocations from retained capacity for the 512-byte step and repeat matched fast and overlapping batches. Qualify runtime guard and glibc join semantics, including clear-child-TID wake ordering and the observed bitset wait. Keep a general Linux process lifecycle in LINUX-PROCESS-01, dependency binding in LINUX-DSO-01, extended state in HELIOS-SIMD-01 and system metadata in LINUX-SYSINFO-01. BOOT-LOWMEM-01 is optional and separate. Defer GEEKBENCH-02 until prerequisites and licensing are established.

Preserve installed Desktop, first-request shutdown, warm restart (not rerun), mount identity scalability and storage contract. Final close and resource accounting admission remain closed under their prior scopes. Storage-error, native cancellation, authorization and MINIX-04 remain BLOCKED. MINIX remains experimental. Installer defaults unchanged.
