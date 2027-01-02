# HELIOS-STACK-01B • Allocation ownership and thread settlement

**Admission PARTIAL. Installed DevVM NOT_RUN.** [Results](helios-stack-01b-results.json) and [checksums](helios-stack-01b-evidence/SHA256SUMS). All historical measurements below come from [01A](HELIOS-STACK-01A.md). No installed generation was changed in Cloud.

## Source and controls

The connected public repository journalehsan/sunlight-os was cloned with full history. Work started on main d44a697219166160f7b697d663bc2a320038e68c (1,677 commits) on branch helios-stack-01b. Both fca0226c1270f7c6a9f70911f0574305279dba20 (generation 19) and its report 004ab319dee43afa4f34c2ec5d59dcde44ef95b0 are ancestors. There are 31 commits after the report through the baseline. Verify with git merge-base --is-ancestor and git rev-list --count 004ab319d..d44a69721. All 108 archived checksums passed. Sibling-independent worker retention and untimed match-all FUTEX_WAIT_BITSET survive. Newer Prism file scopes, service and instrumentation changes require fresh qualification.

Reviewed AGENTS.md, [stack](HELIOS-STACK-01.md), [01A](HELIOS-STACK-01A.md), [Geekbench](GEEKBENCH-01.md), [01A acquisition](GEEKBENCH-01A.md), [01B acquisition](GEEKBENCH-01B.md), [ownership](ownership-boundaries.md), scheduler, VFS registration, description and teardown controls. No proprietary inputs or VM disks required. No loader, W^X, authorization, service policy, installer or wire changes.

Debian 13 Cloud had four CPU equivalents, 16 GiB cgroup memory, 32 GiB filesystem, no KVM, no installed Rust/QEMU initially and no repository Actions workflow. Cargo defaults to x86_64-unknown-none with a kernel linker script. Use the 01A compiler below. The newer nightly tested here failed the x86_64 Step implementation with E0046. Workspace dependencies were fetched from locked resolutions, including the independent descriptor manifest. The checkout alone was insufficient for a cold offline build. Used user-local Debian tools including clang/lld, musl tools, xorriso, QEMU 10.0.13 TCG and OVMF, Limine v8.x-binary aad3edd370955449717a334f0289dee10e2c5f01. Diskless native C guests use two CPUs, no NIC and private firmware variables.

## Confirmed corrections

* d44a69721 introduced an alloc dependency through ipc/src/application_files.rs. Even the no-allocator random service failed to link. The resolution retains the streaming prefix comparison and write_root(temporary, out) interface from main (0e44df33a). Windows compatibility code owns the output String. After integration, 211 IPC tests including maximal identities and 26 Windows tests passed. The bare-metal rand_service release linked successfully. The QEMU receipts below predate this integration. No scope widening.
* Linux hosted kernel library checks bypass the native payload pipeline. Offline VFS registration starts with the workspace lock to retain the yanked spin 0.9.8 pin. A cold concurrent build exceeded 120 s, so the wrapper allows 480 s. The separate descriptor lock reflects workspace versions. Updated the stale foreground proof to the current child, tab and 96-byte scope. Allow the installed Debian Noto Serif font path.
* No proven thread or timer leak was repaired. No extra frees, counter discounts or lease extensions were introduced.

## Heap investigation

The archived four.serial.gz lines 93404 and 94479 show equivalent local acquisition heap samples 5,505,240 and 5,505,752 bytes. Scheduled NTP falls at 94411–94418. In one.serial.gz lines 78450 and 79433 the pair is 5,504,480 and 5,504,992 around 79233–79305. Use zcat and sed -n on the archived files to reproduce. Both are +512 occupied bytes. The old samples lack layouts and owner identifiers. Other intervening work is possible. Historical 9,308 native and 18,452 GNU workers and equivalent page/FD/task boundaries support settlement in those campaigns only.

**Category 7, unresolved ownership.** A deterministic class 3 example uses the actual RegionLedger with 16 then 17 shared mappings. At 32 bytes per slot, 512 reserved bytes become 1,024. Removing the extra mapping and repeating 1,000 times leaves 1,024, clear releases it. This proves one mechanism. It cannot identify either historical allocation. Other candidates include 64 extra 8-byte deadline entries, two 256-byte growths, mixed layouts and rounding. Neither a leak nor an NTP owner follows from size.

### Ownership inventory

Sizes are x86-64 layout requests or formulas. C denotes retained element capacity and T the concrete element type. A logical bound need not equal allocated capacity. Where no separate bound was established, the kernel heap is the outer ceiling. Live object costs and the capacity containing them must not be added twice.

|Site and owner|Request and limit|Lifetime, repetition and expected release|
|---|---|---|
|memory/heap.rs, linked_list_allocator|Layout.size, minimum hole and alignment rounding, 16 MiB virtual heap, normally fully committed, optional 8 MiB seed and 2 MiB growth|Successful alloc to dealloc. Free holes remain reusable. Occupied minus requested is allocator cost. Mapped heap pages persist.|
|sched/thread_admission.rs and process/mod.rs|Process slots C×size_of Process preflight to 512, ready queues 512×8 bytes per reserved core, kernel stack 32 KiB per live worker|Admission reserves before publication. Failed reservations can leave useful capacity. Failed child state unwinds. Finished slots wait for switch off core and reaping. Slots and ready storage reused. EEVDF selection uses scheduler state without a new tree node per wake.|
|sched/mod.rs IPC and waits|Two sorted slot vectors 8C each, at most one entry per slot per kind. Inline futex word, result, deadline. Per-task IPC queues C×element, deferred reply targets up to 64 logical entries|Timeout, wake, cancellation or retirement detach obligations. Vector backing may survive. Repeated peaks can ratchet capacity. Pending replies and pins must settle independently.|
|process/address_space.rs and region.rs|64 VM ledgers, 8 initial slots growing to 512×32 bytes per VM|Borrowers share owner generation. Repeated equal peaks reuse capacity until VM clear. Last teardown owns frames and page table retirement. PTEs and individual physical pages are separate from heap requests.|
|process/layout.rs, runtime and Linux clone|GNU main stack 2 MiB reserved, 16 KiB committed initially, guard and NX maintained. Native runtime worker stack 512 pages plus 2 TLS pages|Runtime join releases stack/TLS after worker completion. GNU owns its pthread memory and may cache stacks until exit. clear_child_tid and wake are completion evidence. Reap releases the private image.|
|memory/shared.rs and shared_quota.rs|Owned and mapped lists 24C each, frame indices 8 per page, fixed 512 quota entries|Map/unmap and owner teardown release references. Per-task list capacity and broker storage can remain. Diagnose both count and bytes.|
|capability/sessions.rs and token_history.rs|Endpoint, capability, shared, VFS and session vectors C×T. Token words in 256×8-byte chunks to 65,536 words (512 KiB payload)|Broker lifetime. Invalidated grants and active sessions must retire. Anti-reuse history can grow intentionally. No independent bound claimed for each vector.|
|process/fd_table.rs and ipc/vfs_registration|Reusable boxed FD slots (archived 10,240 bytes per table), ordinary/service Option pools C×T, IPC retention records|Open descriptions close on last reference. Vacant pool entries and reaped slots can retain high water. Delivery and compensation belong to the exact worker and VM. Sibling exit cannot cancel another valid delivery. Repeated equivalent peaks should plateau.|
|ipc/vfs_registration/executable_input.rs|Single small buffer through 1 MiB or exclusive large NX window. VFS snapshot memory belongs to Ring 3|Authenticated immutable acquisition, success/abort release, initialized leaves and zero aliases treated separately. Upper tables reusable. Match VFS allocation/unmap and inspect both staging flags.|
|timed, net_server and service dispatch|One 4 KiB exchange page at a time plus mapping, endpoint, IPC and deadline metadata. Socket buffers in service heaps|Persistent daemon, periodic transient work. Socket removal and page release attempted on terminal paths. Capacity can grow at new peaks. Measure idle controls.|
|sessiond, pty_server and ssh relay|16 PTY slots with bounded queues, per-session records, shell VM, descriptors, transport buffers|Shutdown cancels foreground, closes endpoints, drains or drops pending output and reaps children. Service pools persist, live PTYs should return to zero. No separate heap-byte cap established for relay state.|

Classify outstanding owners after comparable quiet boundaries. Class 1 requires unreleased state past the release contract, class 2 a later matched release, class 3 an owner plateau with a bound, class 4 a persistent service obligation, class 5 periodic acquisition and release, class 6 a demonstrated sampling or instrumentation artifact. Leave every residual in class 7. A late zero alone cannot prove which owner released it.

### Diagnostic contract

SUNLIGHT_HEAP_ATTRIBUTION=1 enables only native C guests or SSH development payloads with SUNLIGHT_DEV_INPUTS on the bare target. Incompatible allocator modes are rejected. Default builds retain LockedHeap. The wrapper calls the same first-fit methods under the original guard. One nonblocking counter update per transition, no allocation, address recording, callback output or new blocking lock. Sequence covers success, failure and free. Underflow, overflow or missed recording invalidates the run. Size counters track exact requests through 512 plus a larger bin. Only selected powers and larger count go to serial. No backtrace or pointer database.

Measured x86-64 struct 2,112 bytes. nm -S on the diagnostic debug kernel reports COUNTS 2,120 bytes, MISSED 1 byte and PREVIOUS 1,544 bytes, totaling 3,665 static bytes before section padding. Local snapshot payloads are 2,112 and 1,536 bytes respectively, excluding compiler temporaries. No diagnostic heap reservation. Sampling scans task slots and 64 ledgers with PID lookup on changes, adds serial traffic and extends scheduler sampling time. CPU cost and maximum stack depth remain unmeasured.

DEV-BALANCE pairs Layout bytes with allocator used under one guard. DEV-SIZES gives outstanding counts. DEV-LEDGER identifies slot, PID when known, VM generation and old/new capacity. DEV-REGIONS, CAPACITY, READY, POOL, STAGING and BROKER identify static collection sites. Compare with DEV-MEM physical categories and DEV-RESOURCES obligations at common ticks. Cross-family readings are sequential. Missing families are excluded from complete samples. DEV-GAP or invalid counts prevent clean acceptance. Per-size events, individual allocations between samples and capacity swaps within one aggregate cannot be reconstructed. Use command serial offsets, inspect individual ledger transitions and compare repeated windows. Require matching owner growth and lifecycle before assigning bytes. Preserve unexplained differences.

## Time and remote terminal

services/timed/src/main.rs uses a two-second initial delay, bounded IPC waits up to 30 seconds and rechecks the deadline after early wakeups. Success schedules 1,024 seconds plus jitter up to 64 seconds. Failures use backoff with jitter. Persisted automatic settings govern deadline replacement. The UDP exchange in services/net_server/src/main.rs removes sockets. Calling shm_free on completion or error does not by itself prove successful kernel retirement. Hosted protocol, backoff and deadline replacement controls exercise no external network. The installed runner leaves synchronization enabled, brackets attempts with later samples and finds similarly sized earlier intervals without attempts. Check actual durations, successful replies, workload mix, counter changes and owner rows before attribution.

Independent SSH finding remains **unresolved**. In the archived one.serial.gz an occupied session at tick 1803 lasts to 181722 with zero at 181822, close to the fixed 180,000-tick lease. The extra 193 eight-worker batches precede client exit 255. PID 13977 exited zero. The next 43,016-byte acquisition unmapped. sh 12248 and sshl 45 retired with 129 and open=0. PTY inventory returned to 16 free. The recording lacks a manager reason. This timing supports a lease hypothesis. Client loss, timeout, owner loss or another hangup can converge on similar cleanup.

services/sunlight-sessiond/src/ssh_shell.rs now reports the first observed close condition, clock, deadline and reap state. There is no activity renewal. Manager shutdown has a one-second grace and guarded termination with waitpid. PTY generations protect slot reuse. Foreground cancellation and sunshell hangup permit 129. The SSH relay retries small writes after backpressure and pumps bounded reads before status/EOF. Pending output can still be lost on disconnect. Synthetic tests cover close precedence, saturation, draining, retirement and stale handles. No external SSH connection or authentication change. Compare future manager, child, PTY and client timestamps before assigning a cause.

## Reproduction

Run at repository root with populated Cargo caches, Linux development tools and the normal SunlightOS build prerequisites. The native C control expects the release build tools, OVMF_DIR containing OVMF_CODE_4M.fd and OVMF_VARS_4M.fd, Limine and QEMU on PATH. It creates a new target/stack-b.* tree. Native C is independent of installed Helios qualification.

```bash
rustup toolchain install nightly-2026-06-06 --profile minimal -c rust-src,rustfmt,llvm-tools-preview -t x86_64-unknown-none,x86_64-unknown-linux-musl
export RUSTUP_TOOLCHAIN=nightly-2026-06-06
cargo fetch --locked
cargo fetch --locked --manifest-path tools/tests/fd-description/Cargo.toml
mkdir -p target/gnu01/evidence target/stack-ref
bash tools/helios-dynamic-elf/gnu/tests.sh
cargo test --offline --target x86_64-unknown-linux-gnu --lib -p sunlight-kernel -p compat-windows -p sunlight-timed
cargo test --offline --target x86_64-unknown-linux-gnu --lib -p sunlight-ipc -p compat-windows --features compat-windows/process-fixtures
cargo test --offline --target x86_64-unknown-linux-gnu --lib -p sunlight-libc thread
cargo test --offline --target x86_64-unknown-linux-gnu --lib -p sunlight-sessiond --features remote-fixture
cargo test --offline --target x86_64-unknown-linux-gnu -p pty_server --bin pty_server
python3 tools/test_scheduler_host.py
python3 tools/threading_t2_host.py
python3 tools/threading_t2_allocation_host.py
python3 tools/threading_t4b_host.py "$(mktemp -d)/futex"
CARGO_PROFILE_TEST_DEBUG=0 python3 tools/test_vfs_registration_host.py
rustc --edition 2021 --test kernel/src/memory/heap/balance.rs -o target/stack-ref/balance
target/stack-ref/balance
rustc --edition 2021 --test tools/tests/main_stack_ledger.rs -o target/stack-ref/ledger
target/stack-ref/ledger
(cd tools/qualification/helios-stack-01b && python3 -B -m unittest -v)
for f in lifecycle overlap stack; do
  gcc -march=x86-64 -O2 -Wl,-z,noexecstack -fPIE -pie -pthread -DTHREADS tools/helios-dynamic-elf/gnu/$f.c -o target/stack-ref/$f
  for n in 1 4 8; do (ulimit -Ss 2048 && target/stack-ref/$f "$n") || exit 1; done
done
(
  export CARGO_TARGET_DIR=$PWD/target/svc-b
  export RUSTFLAGS="-C link-arg=-T$PWD/services/user-space.ld -C relocation-model=static"
  cargo build --offline --release -p sunlight-sessiond --features ssh-shell-fixture
  cargo build --offline --release -p sunlight-timed
  cargo build --offline --release -p pty_server --features ssh-shell-fixture
)
bash tools/qualification/helios-stack-01b/cloud.sh
(cd docs/architecture/helios-stack-01b-evidence && sha256sum -c SHA256SUMS)
```

[Hosted receipts](helios-stack-01b-evidence/hosted.txt) are per invocation. Scheduler controls and PE subsets overlap other suites. Ignored tests remain excluded. Helpers use the production admission logic with modeled retirement, fixture VMs, placement and trap adapters. The 1,250 batches exercise 10,000 worker admissions. The 1,000 failure rounds, 1,000 sibling sequences, 10,000 Linux wait/wake replays, 1,000 native expiry replays, 1,000 timed schedule replacements and 10,000 accounting pairs are deterministic. No random seed is needed. The nine C runs use host Linux glibc. None of these counts is a native SunlightOS worker count.

## Isolated installed qualification

From a clean checkout containing these commits, with the original stopped generation-19 test installation or its matching isolated successor, run

```bash
RUSTUP_TOOLCHAIN=nightly-2026-06-06 ./tools/run.sh --helios-stack-01b all
```

The runner accepts only .sunterm-02-vm/dev, VM 027e2ea7-2a55-44ae-a3a2-34141f9a19cc, installation 8e5d2848-c29e-48b4-85e2-861406ec1b15, Home 966353ea-2dde-4302-8dd8-046ffbbc8b2c, Alpha user networking, dedicated SSH loopback port 22953. Default and protected machines are ineligible. Requires Python 3.11+, pexpect, OpenSSH, mtools, dosfstools, qemu-img and the existing DevVM build and deployment tools. Keep exclusive use of the VM during the campaign. Leave ample space for serial logs and build staging. Only the installed workflow uses the existing local SSH client setup. Normal guest NTP may access the network.

Replace all with a stage below. Append --dry-run to display the plan without touching VM state. No VM creation, provisioning, repair or forced power-off is part of the runner.

|Stage|Work and review|
|---|---|
|preflight|Verify stopped identity, clean revision, tooling and dedicated loopback config. Prepare fixtures by copying installed Home applications to temporary host storage and verifying every [01A hash](helios-stack-01a-evidence/expected.sha256). Missing or changed fixtures block deployment. See [01A fixture provenance](HELIOS-STACK-01A.md) for reconstruction in a separate staging area. Never overwrite Home to fix a mismatch.|
|build, deploy|dev.sh build with diagnostic environment, then deployment from clean staging while stopped for deploy. Compare version revision, profile, Home and both digests. Each boot runs dev.sh verify, then checks the running triple.|
|idle|4096 MiB, verify native prompt and logout, then 2,250 guest seconds without thread fixtures for startup plus two normal periods. Record successful replies and no-attempt controls.|
|four, one|4096 and 1024 MiB. PTY login, native/GNU/overlap, Linux musl, PE exit 42, native-only and GNU-only controls. At least 1,200 host seconds and 120,100 guest ticks, at least 500 native eight-worker batches each. Repeat GNU pthread, mutex/TLS/return checks, GNU PIE and periodic worker-size execution. Sample at baseline, same prompt before/after, logout and delayed boundary.|
|tight|640 MiB. Require two 91,643,512-byte refusals and exit 126, intervening large startup, subsequent stack success, paired staging receipts and no live staging.|
|cold|4096 MiB fresh boot, native shell, thread, musl and PE control. GUI is an independent manual check.|
|integrity|Stopped qemu-img check, fsck.fat -n of State and private 254 MiB Home partition copy at 1 MiB offset, repeat fixture readback. This does not certify every internal filesystem.|

Boot stages require matching deployment and conclude with offline checks. Resume after a failure using all --from-boot one (or another named boot) on an already matching installation. Each invocation gets a private fresh target/helios-stack-01b directory. Keep earlier attempts with their SHA256SUMS, events.jsonl, process streams, PTY transcripts, launch and serial logs, checkpoint JSON and summary.json. Verify hashes in that directory. The first failing stage stops dependent work. ACPI stop requires service settlement, storage errno zero, vacant parent mappings and descriptions before S5. RAM restoration runs in finally while stopped. On ACPI timeout the VM may remain running. Preserve evidence, use guest shutdown, verify stopped state and restore original_memory from events via SUNLIGHT_VM_DIR="$PWD/.sunterm-02-vm" ./tools/vm.sh config dev --memory 4096 (substitute recorded MiB). A host interruption can also require this recovery.

A PASS stage is scoped to the checks performed. Inspect any PARTIAL delta, missing sync, diagnostic gap or lease cutoff. Never splice unfinished workloads together for duration. Confirm all worker returns, reaps, descriptor closure, GNU clears, native mapping releases, stable capacities and physical categories. Compare like-for-like snapshots after warm-up. Check shutdown and all failed attempts before promotion. On a graphical host, separately export SUNLIGHT_VM_DIR="$PWD/.sunterm-02-vm", run ./tools/vm/dev.sh start and verify, open Terminal, run pwd and /bin/hello-linux, execute the PE fixture as in the cold command transcript, close Terminal and record foreground/PTY release. Use ./tools/vm/dev.sh stop and repeat integrity. Keep the 512 MiB Limine investigation outside this matrix.

## Future Linux bundles

This is a capability assessment, with the same kernel baseline for each bundle. NATIVE_VERIFIED refers solely to the stated historical fixtures. Source anchors include compat-linux/src/lib.rs, compat-linux/src/futex.rs, kernel/src/arch/x86_64/syscall.rs, kernel/src/process, the GNU bundle resolver tests and the 01A report.

|Capability|Classification|Scope or missing evidence|
|---|---|---|
|GNU ELF entry and dynamic loader|NATIVE_VERIFIED|Selected PIE, interpreter, dependency graph and TLS fixtures|
|Bundle dependency closure|HOSTED_VERIFIED|Resolver controls including aliases and origin paths. Runtime plugins need packaging.|
|pthread create/join and TLS|NATIVE_VERIFIED|Qualified widths and return/notification cases only|
|Futex|PARTIAL|Untimed match-all wait/wake. Timed/selective, robust recovery and cancellation remain gaps.|
|Process creation and execve|PARTIAL|Native paths and thread clone do not establish Linux fork/exec semantics|
|Linux wait4|UNSUPPORTED|Explicit reject_linux_wait4 path|
|Signal delivery and timers|PARTIAL|Selected delivery, clocks and deadlines. Full masks, restart, alarm and process timer semantics unqualified.|
|Descriptors, pipes and filesystems|PARTIAL|Description lifetimes and selected reads/mappings tested. Broader fcntl, metadata, locking and permission behavior needs probes.|
|Sockets|PARTIAL|Linux AF_UNIX stream and selected route netlink. Native INET does not provide Linux AF_INET listeners.|
|Event notification|PARTIAL|Selected poll/epoll paths. Server readiness, edge behavior and descriptor reuse require qualification.|
|Cross-process shared memory|UNKNOWN|Private loader mappings and native SHM provide no general POSIX or SysV guarantee.|
|Resource limits|PARTIAL|GNU stack readback. Writable and process-wide limits unqualified.|

|Bundle|Application status|Next representative tests|
|---|---|---|
|Python|UNKNOWN|Startup, extension loading, locale, imports, threads and subprocess|
|PHP CLI|UNKNOWN|Library closure, configuration, file streams and extensions|
|PHP-FPM|UNKNOWN|Master/worker fork, reap, signals, Unix and TCP sockets, shared cache|
|nginx|UNKNOWN|Listeners, nonblocking accept, epoll, timers and worker reload|
|Apache HTTP Server|UNKNOWN|MPM lifecycle, process and thread synchronization, shared memory, pipes and graceful restart|

No application compatibility claim. Keep packaging separate. Recommended next milestone is installed 01B evidence review and any owner-specific correction, followed by generic Linux process, readiness and socket conformance.

## Cloud execution report at handoff

The grouped hosted run completed 407 Rust tests plus eight Python resolver tests with six ignored Rust cases. After the final file-frame edit, standalone VFS registration (170 passed, two ignored) and IPC (211 passed) passed again. Nine offline runner tests include a generation-19 refusal trace augmented with synthetic diagnostics. Formatting passed for the new Rust modules and Python qualification scripts checked. The broader rustfmt check found existing layout differences in kernel/src/ipc/vfs_registration.rs. See [hosted evidence](helios-stack-01b-evidence/hosted.txt).

A 180-second BIOS attempt lacked receipts. A longer BIOS attempt and two OVMF debug boots exposed a general-protection fault during early service initialization, including with the probe disabled. Both UEFI fault sites resolved to linked_list_allocator Cursor::split_current at hole.rs line 69. The allocator was observing damaged state. The first independently confirmed defect was an excessive static call-chain footprint. The pinned debug kernel used 27,976 bytes in Runtime::register alone and 34,008 in the fixed frames including the calling IPC chain, exceeding 32 KiB before entry overhead. The private empty lease template now initializes the already-reserved vacant slot under the runtime lock. Both identities are replaced with the validated registration before publication. No new heap allocation. The fixed subtotal fell to 12,920 bytes, including 6,888 in Runtime::register. The guest passed the earlier failure point.

That debug boot later panicked while reading the FD table in telemetry at tick 567. The corresponding uninstrumented rerun had no completed case at the report cutoff. The spawn and VFS publish frames alone used 24,864 bytes, with nested request encoding and other callees further consuming stack. A second correction encodes requests, transfers and backing releases into their existing buffers. Protocol rejection retains precedence over reserve failure. The later panic's exact causal chain remains open. Run STACK_DEBUG=1 bash tools/qualification/helios-stack-01b/cloud.sh to repeat the focused debug guest. frames.py checks pinned objdump prologues, a regression threshold rather than a full stack-depth proof.

[Intermediate release receipts](helios-stack-01b-evidence/native.txt) show **five cases and 93 created, finished and reaped native workers**. The kernel ran a 1,536 KiB main-stack fixture, worker widths 1/4/8 and ten eight-worker lifecycle batches. All five leaders returned zero with owned_frames=0, fds=0 and stack=0 at reap. The release control reused the native C case manifest and already-linked support binaries, built the bare kernel with --release --no-default-features --features native_c_guest,vfs_c2j3a_candidate and used the diskless Q35 OVMF invocation reflected in cloud.sh and guest.py. Replaying check_cloud.py validated 34 complete samples. The final consolidated wrapper has not been run end to end. Separate bare sessiond, timed and PTY service links passed. A whole desktop build encountered missing musl-gcc while packaging Yazi. The Yazi retry remained incomplete at report cutoff.

[Intermediate counters](helios-stack-01b-evidence/intermediate-release.json) show a separate **512-byte broker capacity**. DEV-BROKER shared went from 0 at tick 101 to 512 at 204 and stayed 512 through the final sample at 2984. capability/mod.rs prepare_shared_region reserves one entry, the table is shared across at most 8,192 active tokens and swap_remove preserves vector capacity on retirement. This boot also grew task storage from 18,368 to 2,351,104 bytes (512 slots) and retained per-core queues. These are boot and workload high waters with a different service mix. The guest has no timed/NTP workload and no installed idle baseline. Neither the broker nor the hosted ledger example attributes the 01A residual. Preserve all original deltas pending native owner evidence.

**Final diagnostic debug control PASS.** After both VFS changes the fixed spawn plus publication subtotal fell from 24,864 to 12,144 bytes. The earlier registration and launch failures did not recur. [Final diagnostic replay](helios-stack-01b-evidence/final-debug.json) validated 18 complete samples, all five cases, ten successful timed batches, 93 worker creations, finishes and reaps, five successful leader receipts and the final completion marker. QEMU exited with the expected debug-exit status 33. The broker again went from zero to 512 reserved bytes by tick 204 and remained there through tick 1774. This verifies a distinct capacity change on the diskless control only. The additional 93 intermediate release workers remain a separate result. Both runs used manually staged native C support artifacts. The combined runner and installed endurance campaign still need independent validation.

**Final diagnostic release control PASS.** The [optimized QEMU run](helios-stack-01b-evidence/final-release.json) completed all five cases after both VFS corrections. The serial replay verified 93 worker creations, finishes and reaps, five clean leader exits and 13 complete diagnostic samples. QEMU returned the expected exit code 33. Shared broker capacity measured 512 bytes throughout those samples. This run did not capture its initial growth. The historical discrepancy and installed DevVM qualification remain open.
