# SunlightOS vs. Redox OS: Gap Analysis and Mercury Roadmap

**Technical report and proposed roadmap | Day 205, December 27, 2026**

**Main conclusion:** Redox is currently ahead in general-purpose operating-system maturity, hardware support, filesystem capability, development tooling, and software ecosystem. SunlightOS is no longer only an experimental kernel: its integrated desktop, native services, Helios, independent browser, and Wise Owl have created a distinct product direction. The best way to compete with Redox is not to copy every Redox capability; it is to close the foundational gaps while preserving Sunlight's identity.

My proposal for Mercury 1.0 is to first build a reliable installed system for x86_64, then complete the development tooling and independent distribution. ARM64 should follow, with RISC-V after that, rather than putting the first release at risk.

## Specialized experience dependency

The [Experience Platform architecture](../architecture/sunlight-experience-platform.md) defines one modular foundation for desktop, server, kiosk, signage, Big Screen and future automotive work. Kiosk and signage depend on Display, Session Manager, UAC, SunApp launch authorization, Persistent State and the servicing contract. Fleet control must not become a parallel installer or remote shell. Big Screen follows the restricted fullscreen session and directional-input contracts. Automotive remains research-only and isolated from vehicle control. These profiles are product milestones, not separate Mercury distributions.

## Mercury system servicing dependency

The [official system servicing policy](../architecture/sunlight-system-servicing.md)
and [implementation roadmap](../architecture/sunlight-system-update-roadmap.md)
refine the installed-system and release work below. Complete the independent
SunApp lifecycle before implementation of System Updater milestones. Keep core
system generations and optional system features under signed system-release
authority, ordinary applications under SunApp-First and `sunpkg`, and user
Home/State independent of image replacement. The developer DevVM rollback is
not production update qualification. Sequence optional feature contracts and
signed full-image rollback before incremental transactional patches; qualify
per-service live updates only for eligible services, and keep kernel live
patching experimental. Mercury release acceptance requires invalid-signature,
wrong-baseline, interruption, power-loss, failed-boot, State-corruption and
preservation/rollback gates from the roadmap.

# 1. Scope and method

- SunlightOS: [main repository](https://github.com/journalehsan/sunlight-os), [commit 4facd9a dated December 27](https://github.com/journalehsan/sunlight-os/commit/4facd9ac623cf92e6addfe384a4a78cfcdfc09e7). Architecture files, manifests, qualification reports, and selected code were reviewed.

- Redox: [build-system repository](https://github.com/redox-os/redox), [commit 3c9b9cd dated December 24](https://github.com/redox-os/redox/commit/3c9b9cd92e35d5f8ff71b3ae5ab0c4b97cd6687b), [kernel](https://github.com/redox-os/kernel/commit/6b7804d78110303cb58d7c983f32744abd1be1a6), [relibc](https://github.com/redox-os/relibc), [RedoxFS](https://github.com/redox-os/redoxfs), and [official book](https://github.com/redox-os/book/commit/79389e582901160cee18198ff9d61f2103de4069).

- This is a documentation and code review, not a rerun of tests on either operating system. PASS reports are valid only for their stated environments. A result not found in the repositories does not prove that a capability is absent. For example, the Sunlight README is older than the scheduler and TLS commits; the Redox Book also lags some recent commits.

- Your day-205 figure (861,302 source lines in the afternoon report) shows the project's scope. A direct comparison with the line count of the Redox build repository is invalid because Redox spreads its code across multiple repositories.

# 2. Capability gap matrix

| Area | Redox | SunlightOS | Relative status |
| - | - | - | - |
| Kernel and SMP | Microkernel, EEVDF | Microkernel, EEVDF with RR rollback | Same family; maturity needs equal testing |
| Ring 3 ownership | Schemes and independent drivers | Runtime VFS namespace, FAT interpretation, net, Display, audio, and supervisor are Ring 3; Ring 0 retains syscall/IPC routing, capability and descriptor checks, block transport, boot extent/lease admission, mmap/procfs compatibility and selected drivers | Different split; Sunlight's VFS service ownership is established, while the remaining Ring 0 mechanisms and integration gates are explicit |
| Memory | Initial OOM handler, VM, SMP | PMM/VMM, COW, zram, stack and heap optimization | Different strengths |
| Storage | Operational RedoxFS, checksums, COW, encryption | Installed FAT32/ramfs; experimental SunFS | Large gap |
| Hardware | NVMe, AHCI, IDE; physical NICs; incomplete USB | VirtIO, VMware, USB, and PS/2; narrower physical coverage and needs audit | Redox ahead |
| Networking | smoltcp, socket services, ported tools | net_server, DHCP/DNS, TLS, certificates, SSH development | Close in VM; NIC and ABI gap |
| ABI and libc | relibc, linker, pthread, POSIX | sunlight-libc + native std + Helios | Redox ahead in breadth |
| SDK and build tooling | Rust Tier 2 target, Redoxer, cross toolchain | Custom toolchain and build harness; independent external tooling remains a gap | Redox ahead |
| Third-party applications | Git, Bash, FFmpeg, Nginx, COSMIC apps; more ports | Helios and selected samples, Qt still partial | Large gap |
| Packages and updates | pkgutils, Cookbook, build server | DevVM deployment and rollback for development; general package manager not confirmed | Large gap |
| Graphics | Orbital, software Mesa, early Wayland | Vortex, native UI, Wayland, VirtIO 2D, experimental VirGL | Sunlight has a distinct direction; no overall winner |
| Browser | NetSurf, Servo, and a Firefox port in the repository | Rapid Rabbit / Golden Fish / SunJS; limited JS with security work in progress | Redox ahead in web compatibility |
| Everyday desktop | Ported tools and Orbital | Control Panel, Files, Monitor, Calendar, Reminders, Melody Mina | Sunlight has an integrated native identity |
| Local intelligence | No equivalent system found in the reviewed sources | Wise Owl, logic, memory, retrieval, limited reasoning | Sunlight differentiator |
| CPU architecture | x86_64, i586, ARM64, RISC-V with limitations | x86_64; ARM64 and RISC-V planned | Redox ahead |
| Release and community | Multi-year project and multi-repository ecosystem, MIT | Rapid development, extensive documentation; license and release contract need stabilization | Redox ahead |

# 3. Architectural analysis: where do we differ?

## Kernel, IPC, and security

Both projects aim to keep mechanisms in Ring 0 and policy in Ring 3. Redox exposes resources through Schemes and descriptors in process namespaces. Sunlight uses IPC, capabilities, service identity, and an independent VFS. These architectures can produce similar results; Sunlight does not need to imitate Redox-specific APIs.

An important point is that both use EEVDF. [Redox EEVDF commit](https://github.com/redox-os/kernel/commit/58283f63fe50fda5695cfd851eca3b858788a8e9), [Sunlight EEVDF document](https://github.com/journalehsan/sunlight-os/blob/4facd9ac623cf92e6addfe384a4a78cfcdfc09e7/docs/kernel/scheduler-eevdf.md). Redox also added opt-in direct switching and delegation of part of a timeslice in September ([commit](https://github.com/redox-os/kernel/commit/bcbac2f7545c6927dff5dd0d7ca492dbfad9680c)). This is an idea for investigating IPC cost, not a recommendation to copy it.

Sunlight's C2K6E report records a zero result for its scoped residual-call-site inventory, while its results ledger records production integration as `NOT_RUN`. That result should not be read as a complete filesystem cutover. The current source keeps Ring 0 syscall and IPC routing, caller identity and capability enforcement, descriptor and lifecycle checks, block transport, boot fstab/PARTUUID and extent/lease admission, mmap enforcement, and synthetic procfs formatting; `vfs_server` owns the runtime namespace, pathname resolution, FAT metadata and filesystem policy. [VFS report](https://github.com/journalehsan/sunlight-os/blob/4facd9ac623cf92e6addfe384a4a78cfcdfc09e7/docs/filesystems/vfs-final-residual-ownership-retirement.md) · [Ring 0 report](https://github.com/journalehsan/sunlight-os/blob/4facd9ac623cf92e6addfe384a4a78cfcdfc09e7/docs/architecture/ring0-ownership-audit.md)

Priority should go to authenticated service identity, least-privilege manifests, revocation, IPC generation, DMA control, and recoverable lifecycle. Moving a driver to Ring 3 alone does not prove DMA security. Avoid creating a second owner for any resource. UAC and State Storage are useful Sunlight features; however, [State Policy](https://github.com/journalehsan/sunlight-os/blob/4facd9ac623cf92e6addfe384a4a78cfcdfc09e7/docs/architecture/sunlight-state-policy-01.md) explicitly marks native transport and the multi-user matrix as unverified.

**Evidence comparison:** [Schemes](https://github.com/redox-os/book/blob/79389e582901160cee18198ff9d61f2103de4069/src/schemes.md) · [Redox Security](https://github.com/redox-os/book/blob/79389e582901160cee18198ff9d61f2103de4069/src/security.md) · [Sunlight ownership](https://github.com/journalehsan/sunlight-os/blob/4facd9ac623cf92e6addfe384a4a78cfcdfc09e7/docs/architecture/ownership-boundaries.md).

## Memory, performance, and stability

Sunlight uses zram, COW, demand-backed stacks, and an optimized heap. [Alpha integration](https://github.com/journalehsan/sunlight-os/blob/4facd9ac623cf92e6addfe384a4a78cfcdfc09e7/docs/architecture/sunlight-alpha-integration-01.md) records a desktop memory reduction from 574.34 to about 321 MiB under specified KVM conditions, and [Audio Memory](https://github.com/journalehsan/sunlight-os/blob/4facd9ac623cf92e6addfe384a4a78cfcdfc09e7/docs/architecture/sunlight-audio-mem-01.md) reports 10 consecutive shutdowns in a 512 MiB VM after the allocator fix. These data are valuable, but RAM usage cannot be compared between two systems without matching images and workloads.

Redox added an [OOM handler](https://github.com/redox-os/kernel/commit/3637aa20606ef83d95c156209b188729c01ebe3d) in November. That does not mean it is fully protected from memory pressure. For Sunlight, EEVDF divide-by-zero, fairness, migration, direct wakeup, and VFS latency regression should be prioritized. The existing [IPC roadmap](https://github.com/journalehsan/sunlight-os/blob/4facd9ac623cf92e6addfe384a4a78cfcdfc09e7/docs/ipc/syscall-and-ipc-performance-roadmap.md) is a suitable starting point. Enable FastLane only after handshake, backpressure, timeout, and safe teardown are proven.

## Filesystem: the largest disparity

RedoxFS, inspired by ZFS, is the operational default filesystem. It has COW, data and metadata checksums, encryption, build tools, and resize support, and is available from Linux through FUSE. [RedoxFS project](https://github.com/redox-os/redoxfs/tree/581378a4d6f4e2750478c1d010a65cdaca24cf03)

SunFS, inspired by F2FS, makes a different and reasonable choice: segment-based design with recovery correctness as the priority. However, [lib.rs](https://github.com/journalehsan/sunlight-os/blob/4facd9ac623cf92e6addfe384a4a78cfcdfc09e7/sunlight-sunfs/src/lib.rs) explicitly describes an experimental engine tested on the host, without a native device adapter or production integration. The [SunFS design](https://github.com/journalehsan/sunlight-os/blob/4facd9ac623cf92e6addfe384a4a78cfcdfc09e7/docs/sunfs/README.md) also defers encryption and compression until after recovery correctness. Keep current FAT32 as a recovery path, but bring SunFS to a usable state on a real secondary VM disk and then as an experimental root. Encryption and snapshots should be later milestones, not entry requirements for the first stable engine.

## Drivers and hardware installation

[Redox Hardware Support](https://github.com/redox-os/book/blob/79389e582901160cee18198ff9d61f2103de4069/src/hardware-support.md) lists SATA/AHCI, NVMe, IDE, Intel and Realtek Ethernet, and multiple architectures. [Actual hardware reports](https://github.com/redox-os/book/blob/79389e582901160cee18198ff9d61f2103de4069/src/hw-reports.md) show that Redox also has USB, input, networking, or boot limitations on many laptops. Treat Wi-Fi and Bluetooth as shared gaps or unverified areas for both projects.

Sunlight has booted on a real ThinkPad, and its VirtIO and VMware drivers have proven valuable in the VM. In [HW-USB-07](https://github.com/journalehsan/sunlight-os/blob/4facd9ac623cf92e6addfe384a4a78cfcdfc09e7/docs/drivers/hw-usb-07-qualification.md), Q35 takeover and independent reads PASS, but controller replacement remains blocked and HID alongside storage is partial. For a real T480 installation, NVMe, Intel Ethernet after PCI ID registration, ACPI, keyboard/touchpad, USB, and the recovery path matter more than adding another CPU architecture. A driver in source or a successful boot does not imply a stable daily experience.

## ABI, third-party applications, and developers

Redox provides POSIX in userspace through [relibc](https://github.com/redox-os/relibc), with runtime, loader, pthread, synchronization, and C tests. Redox usually ports Unix software through rebuilding or patching rather than running every Linux ELF unchanged. The [official Rust target](https://doc.rust-lang.org/rustc/platform-support/redox.html) is Tier 2 for x86_64; the ABI is not yet declared stable. Redoxer lets developers outside the project cross-build and test inside a VM. [CI guide](https://github.com/redox-os/book/blob/79389e582901160cee18198ff9d61f2103de4069/src/ci.md)

Sunlight has two paths: native Rust and a C runtime, plus Helios for Linux binary ABI. [Ownership documentation](https://github.com/journalehsan/sunlight-os/blob/4facd9ac623cf92e6addfe384a4a78cfcdfc09e7/docs/architecture/ownership-boundaries.md) shows that Linux syscall dispatch is still in Ring 0. This path has potential value for ready-made Linux software, but it must be proven with real tests for dynamic ELF, TLS threads, futex, signals, poll/epoll, sockets, and descriptor settlement. Qt/Qalculate is an important signal: [QT-48/49](https://github.com/journalehsan/sunlight-os/blob/4facd9ac623cf92e6addfe384a4a78cfcdfc09e7/docs/apps/helios-qt-interactive-qualification.md) still does not confirm a complete GUI runtime.

Redox reports Git, Bash, Make, FFmpeg, OpenSSH, Nginx, and parts of COSMIC in practice. [Confirmed applications (August 2026)](https://github.com/redox-os/book/blob/79389e582901160cee18198ff9d61f2103de4069/src/important-programs.md). In December, [Node.js and Qt6 recipes](https://github.com/redox-os/redox/commit/3c9b9cd92e35d5f8ff71b3ae5ab0c4b97cd6687b) also changed; a recipe does not mean that every application runs completely.

Instead of hundreds of shallow ports, select 15 to 20 reference applications. Each should have its own build, launch, workload, close/restart, memory/FD/IPC settlement, and regression coverage.

## Distribution, installation, and updates

Redox has [pkgutils](https://github.com/redox-os/pkgutils) and [pkg](https://github.com/redox-os/book/blob/79389e582901160cee18198ff9d61f2103de4069/src/pkg.md) for installing binaries on the live system. The [pkgar design](https://github.com/redox-os/book/blob/79389e582901160cee18198ff9d61f2103de4069/src/package-management.md) targets verification and transferring only changed parts. Cookbook and package servers are major factors in its ecosystem growth.

Sunlight has [DevVM-01](https://github.com/journalehsan/sunlight-os/blob/4facd9ac623cf92e6addfe384a4a78cfcdfc09e7/docs/architecture/sunlight-devvm-01.md) for QCOW2 installation and recovery and [DevVM-02](https://github.com/journalehsan/sunlight-os/blob/4facd9ac623cf92e6addfe384a4a78cfcdfc09e7/docs/architecture/sunlight-devvm-02.md) for online Monitor deployment with ABI guards and digests. This infrastructure is excellent for development, but its documentation says it is limited to a trusted host and Monitor; it is not yet a general package manager. Reuse the same staging/verify/rollback mechanism for an SDK and signed packages, with installation owned by a Ring 3 service and UAC for administrative changes. A new Sunlight server can host an experimental repository, but its trust chain must be independent of TLS.

## Graphics, desktop, browser, and local intelligence

Redox uses Orbital with Mesa software rendering and Intel mode setting; the [graphics book](https://github.com/redox-os/book/blob/79389e582901160cee18198ff9d61f2103de4069/src/graphics-windowing.md) does not confirm general hardware acceleration. More importantly, despite the older book section, [initial Smithay-based Wayland support in Orbital was merged on November 30](https://github.com/redox-os/orbital/commit/5dd55e2b97cf0992768b5710250141d8d9d1e0c6). [Mesa/Firefox Wayland fixes](https://github.com/redox-os/redox/commit/49e33dd41ef9eb6cbe21cefd1070e4dbc463ae1e) are also recorded. These changes do not prove complete Wayland or Firefox support without defects.

Sunlight uses Vortex, a native toolkit, a Wayland adapter, and a native Display. [COMP-05I](https://github.com/journalehsan/sunlight-os/blob/4facd9ac623cf92e6addfe384a4a78cfcdfc09e7/docs/architecture/sunlight-gpu-comp-05i.md) reports VirGL frame delivery in the VM with reduced latency and settlement, but COMP-06 is blocked and direct GPU scanout is unverified. We can build a strong GPU path in the VM; at the same time, GUI compatibility, real compositing, HiDPI, clipboard, IME, and accessibility matter more than the FPS number of a demo.

Sunlight has a clear personality in its integrated native experience, from shell and windows through Control Panel, Monitor, Files, Calendar, and Melody Mina. Native video playback 04A succeeded in the 320×240/24 scenario, while [04B](https://github.com/journalehsan/sunlight-os/blob/4facd9ac623cf92e6addfe384a4a78cfcdfc09e7/docs/architecture/sunlight-media-04b.md) remains PARTIAL. Full Hayro PDF support is currently host-only according to the README. Preserve the UX while keeping host capability distinct from native product capability.

On the web, Redox has [Servo 0.7](https://github.com/redox-os/redox/commit/a212301301d2131f75b505fc8896e998673f364e) and a [Firefox port](https://github.com/redox-os/redox/commit/29e2c72584b5addc7ff25cf313c2461784573069). Golden Fish and SunJS are lightweight independent Sunlight projects. The [RR/GF baseline](https://github.com/journalehsan/sunlight-os/blob/4facd9ac623cf92e6addfe384a4a78cfcdfc09e7/docs/browser/RR-GF-BASELINE-01.md) shows that general JS execution was intentionally disabled in that baseline; [GF-DOM-01](https://github.com/journalehsan/sunlight-os/blob/4facd9ac623cf92e6addfe384a4a78cfcdfc09e7/docs/browser/GF-DOM-01.md) confirms mutation only within the host/trusted-fixture boundary. The [Firefox compatibility harness](https://github.com/journalehsan/sunlight-os/blob/4facd9ac623cf92e6addfe384a4a78cfcdfc09e7/docs/browser/GF-RENDERING-TARGETS-01.md) is a suitable tool for standards progress. Until origin isolation, cookie/storage, sandboxing, TLS, navigation, and event-loop behavior are verified, do not present the browser as ready for banking or sensitive accounts.

Wise Owl is a real differentiator. [OWL-QUALIFICATION-01](https://github.com/journalehsan/sunlight-os/blob/4facd9ac623cf92e6addfe384a4a78cfcdfc09e7/docs/wiseowl/OWL-QUALIFICATION-01.md) reports four daemons at 12.39 MiB PSS in an Arch container and limited independent tests with zero external invocations; native runtime is NOT_RUN and the stock Arch desktop is BLOCKED. It should progress as a small independent local-first service, without replacing work on storage, security, and operating-system compatibility.

# 4. Proposed SunlightOS roadmap to Mercury 1.0

The dates are planning proposals; passing each phase requires PASS results from specified tests, not merely a calendar date or commit count. The Mercury target remains December 2028.

| Phase | Proposed period | Goal |
| - | - | - |
| Zero | January 2027 | Baseline both systems and stabilize contracts |
| 1 | January to March 2027 | Stability, IPC, security, and Ring 3 ownership |
| 2 | April to June 2027 | SunFS and x86_64 hardware |
| 3 | June to September 2027 | libc/Helios, SDK, packages, and updates |
| 4 | October to December 2027 | Desktop and server pilot, software ecosystem |
| 5 | 2028 | Hardening, Beta, release qualification, and Mercury |

Two streams can proceed in parallel: Foundation (stability, storage, drivers, ABI, distribution) as the critical path; Experience (Rabbit, Wise Owl, UI, and media) with a defined budget and use of the new online-deployment tools. Start ARM64/RISC-V after platform abstraction is stable; demanding complete parity for 1.0 at the expense of data and security is not justified.

## Phase zero: a repeatable comparison frame

- **SUNLIGHT-REDOX-BASELINE-01:** Exact checkout of both systems, plus image version and package/toolchain provenance. QEMU/KVM on the same host, with 1/2/4 vCPUs and 512 MiB/1/2 GiB, BIOS/UEFI boot, and identical disk and network conditions.

- Define two profiles for each OS (server and desktop). Measure guest resident RAM, PMM, p95 boot-to-ready, idle CPU, syscall/IPC latency, open/read/write/fsync, and networking. Use identical tools and workloads, with at least five independent runs and valid percentiles.

- Build a table of 20 to 30 capabilities with columns for implemented / host / native / physical / release / failure-recovery. A missing capability or an application that does not build must be explicitly BLOCKED or UNKNOWN, not treated as a presumed zero score.

- **Gate:** Repeatable Markdown and JSON report, pinned revisions, logs, ISO version, and test conditions. Do not use historical benchmarks for direct comparison.

## Phase 1: foundation and microkernel

- **SUNLIGHT-SCHED-EEVDF-02:** Fix panic, fairness, and wake/migration behavior; test 1/2/4/8 and more vCPUs, CPU-bound/interactive/I/O workloads, and RR rollback. Run a 48- to 72-hour soak in a test VM without panic, deadlock, or unjustified resource growth.

- **SUNLIGHT-IPC-PERF-01:** Separate syscall, enqueue, service work, reply, and scheduling costs. Fix the open/close regression before enabling FastLane. Proposed target: recover at least Sunlight's historical baseline under a matching workload, then improve step by step rather than reducing timeouts or bypassing VFS.

- **SUNLIGHT-BOUNDARY-01:** Verify the actual Ring 0/Ring 3 contract before
  moving code. Keep runtime VFS policy in the service, and qualify any proposed
  movement of procfs/netlink formatting, session defaults, launch/mount policy
  or drivers separately from the Ring 0 routing, capability, block-admission,
  mmap and compatibility mechanisms that remain required.

- **SUNLIGHT-STATE-02:** Complete native State Storage, UID/session isolation, quotas, crash recovery, UAC cancellation, and revocation. KV, Wise Owl, and services must use only their valid contracts.

- **SUNLIGHT-FASTLANE-01:** Treat ring/doorbell as a candidate only; prove memory bounds, owner death, stale tokens, resource settlement, and fallback before activation.

## Phase 2: storage and real devices

- **SUNFS-NATIVE-01:** Add a block adapter and a read-only mount on a separate disk; compare hosted and native hashes, use crash/fault injection, and preserve checkpoints.

- **SUNFS-NATIVE-02:** Add writable mount, fsync, atomic rename, inode lifetime, GC, disk-full handling, and 1,000 injected power-loss scenarios; provide fsck/mkfs/check without silent corruption within the tested scope.

- **SUNFS-BOOT-01:** Evaluate root/home candidates, migration backup, rollback, and recovery media, then handle encryption and snapshots as separate milestones. Keep FAT32 for the ESP and fallback.

- **SUNLIGHT-HW-01:** Register PCI/USB/ACPI devices for a T440p, T480, and one desktop. Prioritize NVMe and AHCI based on real need, complete Intel/Realtek NIC and single-owner USB support, and examine IOMMU or DMA mediation together with lifecycle and revocation.

- **SUNLIGHT-REALHW-01:** On the device and test disk, perform repeated cold boots and shutdowns, networking, write/read, USB hotplug, audio, and seven days of controlled use. Announce Wi-Fi and suspend/resume support only with evidence.

## Phase 3: ecosystem and SDK

- **SUNLIGHT-LIBC-02:** Build a POSIX and ABI matrix (process, pthread, signal, file semantics, poll, networking, mmap, dlopen/loader), with C/Rust tests and denial cases. Review native and Helios separately.

- **HELIOS-ABI-03:** Create an executable suite for musl and dynamic ELF, futex, TLS, epoll, and signals; then GUI/Wayland and at least one selected Qt application through complete interaction testing.

- **SUNLIGHT-SDK-01:** Provide an independent x86_64 target for user applications, rather than only bare metal, with sysroot, Cargo wrapper, and C/C++ toolchain; build and test must work without cloning the complete operating system. An upstream Rust target is a long-term goal.

- **SUNLIGHT-PORTS-01:** Start with useful coreutils, Git, Bash, SQLite, curl, and SSH; then Python, FFmpeg, Nginx, and one GUI tool such as Qalculate. Every port needs a recipe, pinned version, license, test, and runtime report.

- **SUNLIGHT-PKG-01:** Implement manifest and ABI compatibility, metadata and payload signatures, dependency resolution, staging, atomic install/upgrade, rollback, and database reconciliation. Test tampered packages, power/network loss, low disk, and downgrade. Package signing must be independent of HTTPS and the server.

- **SUNLIGHT-PKG-02:** Provide an experimental repository server, reproducible mirror, CLI search/install/remove/upgrade, SDK cache, and release signing. Add an App Store GUI later on the same service, rather than creating a second package manager.

- **Gate:** A developer must be able to build, package, install, and run an application outside the complete checkout, then roll its new version back without rebooting.

## Phase 4: real use and product differentiation

- **SUNLIGHT-DESKTOP-BETA-01:** Qualify window lifecycle, Wayland, input, DPI, clipboard, navigation, and accessibility; install native and third-party apps without resource leaks; test at 512 MiB and 1 GiB.

- **GF-WEB-QUALIFICATION-01:** Qualify CSS/DOM/viewport/JS on the harness and a standards subset, plus origin/sandbox/storage, TLS security, and cancellation; test independently on native and Wayland.

- **OWL-NATIVE-01:** Add persistent native memory through State Storage, memory limits, shutdown/restart, offline provider, invalid-access denial, and measurement of the complete process stack.

- **SUNLIGHT-SERVER-01:** Qualify headless installation, production networking and SSH with UAC, log rotation, watchdog, backup, a selected HTTP service, and resource limits; include ACLs and signed packages.

- **SUNLIGHT-KIOSK-01:** Pilot one display on staging, with recoverable networking and playback and no user escape from kiosk mode. For Horizon, verify endpoint model and protocol (PCoIP/Blast) separately; compatibility cannot be assumed.

## Phase 5: Mercury and release

- Release an x86_64 Beta with a hardware compatibility matrix, reproducible images, rollback, crash reports, SBOM/dependency inventory, signing, and a support policy.

- The [README](https://github.com/journalehsan/sunlight-os/blob/4facd9ac623cf92e6addfe384a4a78cfcdfc09e7/README.md) still describes MIT / Apache-2.0 as undecided, and the two checked LICENSE names returned 404. Before public distribution, clarify the project license and the rights for works, vendors, and image/media content; this is not legal advice or proof that all licenses are absent.

- Hold a freeze for P0/P1, then test cold boot and update, recovery, multi-user operation, failed services, and OOM conditions. Release notes must list incomplete capabilities separately.

- After the architecture/platform boundary is stable, begin an independent ARM64 bring-up and then RISC-V. The detailed schedule depends on risk and test results.

# 5. Practical priority order

If we choose only five tasks starting this week:

1. **SUNLIGHT-REDOX-BASELINE-01:** Independent empirical comparison, rather than line count.

2. **SUNLIGHT-SCHED-EEVDF-02 + IPC-PERF-01:** Resolve the stability and VFS interaction so the test foundation becomes reliable.

3. **SUNFS-NATIVE-01:** Turn the design and engine into a filesystem that can mount and recover in Ring 3.

4. **SUNLIGHT-PKG-01:** Turn the development deployment experience into a secure distribution path coordinated with SunFS.

5. **SUNLIGHT-HW-01:** Register and prioritize real T480/NVMe/Ethernet hardware alongside the Foundation work.

At the same time, continue Golden Fish and Wise Owl in a limited, steady way; they are important reasons SunlightOS will not become merely another Redox.

**The final measure of competition:** not the number of services or applications listed in a README, but whether an independent user can install the system on target hardware, store files reliably, install and update an application, use networking and the desktop, and recover after a failure. If that cycle PASSes without developer intervention, Mercury is a real and competitive operating system.
