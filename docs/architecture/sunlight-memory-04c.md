# SUNLIGHT-MEMORY-04C: Staged kernel ELF lifetime and reclamation readiness

December 20, 2026. The ordinary PC BIOS artifact occupies **75,655 pages (295.53 MiB)** as a Limine file. Its **78,669-page (307.30 MiB)** loaded kernel occupies a different physical range. The staged bytes are still present at desktop settlement. They are a candidate for a future ownership handoff; **zero pages are qualified for release, and zero pages were released**.

This audit uses the [04 kernel census](sunlight-memory-04.md), [04A heap qualification](sunlight-memory-04a.md), [04B physical ledger](sunlight-memory-04b-results.json), [05A ownership correction](sunlight-memory-05a.md), and [05C release hold](sunlight-memory-05c.md). The [04C ledger](sunlight-memory-04c-results.json) includes exact hashes, ELF sections, physical intervals, source inventory, application and shutdown checkpoints, and failed attempts. Raw evidence is under [target/memory-04c](../../target/memory-04c/README.md). Profile letters are local to this report: **A** embedded/eager, **B** embedded/demand, **C** module/eager, **D** module/demand. 04B's module B and C are this report's C and D.

## Artifact decomposition

Values are bytes unless marked PFNs. The A/C/D columns use frozen 04B inputs. B is a separate isolated build; differences across build cohorts do not measure a stack-policy effect. Its same-source eager build is the control for that comparison. The stock selectors and bundled applications were retained.

The rebuilt eager control is 309,621,744 bytes (75,592 staged PFNs, 78,606 image PFNs). The only selected feature difference produces one additional staged and one additional loaded page for B in that pair. The first two packaged rebuilds reached entry but failed PMM initialization in both stack modes: the link maps showed the nested checkout applied the same linker script twice, causing coincident kernel start and end symbols. The corrected invocation supplies the ordinary linker flags once and preserves these failed harness artifacts separately.

| Component | A · embedded eager | B · embedded demand | C · module eager | D · module demand |
|---|---:|---:|---:|---:|
| Packaged kernel ELF | 309,879,792 | 309,625,840 | 123,765,744 | 123,769,840 |
| PT_LOAD file payload union | 309,872,342 | 309,615,542 | 123,756,614 | 123,759,718 |
| PT_LOAD memory union | 322,225,023 | 321,968,223 | 136,109,295 | 136,112,399 |
| Executable `.text` | 1,534,574 | 1,537,598 | 1,546,782 | 1,549,806 |
| Read-only `.rodata` | 290,888,384 | 290,628,560 | 104,760,448 | 104,760,528 |
| Initialized writable (`.data`, `.got`, `.telemetry`) | 17,446,784 | 17,446,784 | 17,446,848 | 17,446,848 |
| Zero-fill `.bss` | 12,348,945 | 12,348,945 | 12,348,945 | 12,348,945 |
| Linked build-ID note | 36 | 36 | 36 | 36 |
| In-load file and memory padding | 2,564 / 6,300 | 2,564 / 6,300 | 2,500 / 6,236 | 2,500 / 6,236 |
| Virtual gaps between loads | 2,706 | 5,554 | 4,386 | 5,378 |
| File bytes outside PT_LOAD | 7,450 | 10,298 | 9,130 | 10,122 |
| Of which ELF headers / section name strings / other gaps and padding | 808 / 71 / 6,571 | 808 / 71 / 9,419 | 808 / 71 / 8,251 | 808 / 71 / 9,243 |
| Kernel DWARF / symbol table / symbol strings in staged file | 0 / 0 / 0 | 0 / 0 / 0 | 0 / 0 / 0 | 0 / 0 / 0 |
| Separate debug companion file | 327,569,064 | 327,338,384 | 141,503,144 | 141,530,440 |
| Companion DWARF / symbol table / symbol strings | 17,451,454 / 47,208 / 189,849 | 17,474,475 / 47,256 / 190,051 | 17,497,407 / 47,640 / 191,580 | 17,520,366 / 47,688 / 191,782 |
| Trailing bytes in staged allocation's last PFN | 3,088 | 3,088 | 3,088 | 3,088 |
| **Staged file PFNs / resident image PFNs** | **75,655 / 78,669** | **75,593 / 78,607** | **30,217 / 33,231** | **30,218 / 33,232** |
| External archive file / pinned PFNs | 0 / 0 | 0 / 0 | 89,785,609 / 21,921 | 89,785,609 / 21,921 |

The file size reconciles to PT_LOAD file bytes plus bytes outside loads. The load union is formed from the actual headers; the resident allocation spans the rounded interval including intersegment gaps. All four have the same 17,301,504 bytes of static PMM bitmap and owner map inside their image backing. BSS adds zero-fill **only to the loaded image**. In A, .rodata alone accounts for 93.87% of the staged file bytes. Stripping the kernel's outer DWARF and static symbols is already in effect. The companion has identical addresses, flags, sizes and hashes for all three PT_LOAD file payloads. Host lookup of the measured entry PCs resolved to the kernel startup source with those companions.

Resource subcomponents below are subsets, not rows to add to the ELF totals. LTO leaves anonymous linked slices; `.rodata` also contains code constants, other bootstrap binaries and metadata. The measured eager `.rodata` reduction is **186,127,936 bytes**. The [04 artifact evidence](sunlight-memory-04.md#2-artifact-and-static-allocations) identifies the 93,680,280-byte nested VFS ELF in A. The comparable RAMFS carve is 22,719 image PFNs in embedded mode, zero in module mode. The archive contains 89,475,676 stored block bytes, 275,400 descriptor bytes and 34,533 inventory/header bytes. The previous 05A content bridge covers 93,018,292 distinct seed bytes with copies in three physical domains; it is attribution for that cohort, not a new estimate of every anonymous resource slice or of independently reclaimable pages. Outer ELF stripping cannot touch the headers/debug data of a nested ELF inside a loadable slice. Any such packaging work would need an asset-by-asset inventory and executable/diagnostic parity; none was removed here.

## Ownership and final-use boundary

[Limine v8 reference](../../target/memory-04b/limine-v8-limine.c) loads the kernel file with `freadall`, builds a separate executable allocation with `elf64_load`, and publishes an executable-file response with the original file pointer, path and command line before x86 handoff. This reference describes the loader path; deployed object identity comes from the iso/loader hashes, file descriptors and guest physical reads. Exact source-to-loader-binary provenance was not established by 04B or 04C. A file on disk has no guest RAM charge until the bootloader copies it. Equality of staged and packaged bytes authenticates a physical range in this measurement; it does not infer aliasing or ownership.

In the reproduced historical BIOS A map, the staged file begins at physical `0x6d7bc000` and the loaded image begins at `0x5a46f000`. The HHDM alias `0xffff80006d7bc000` translates back to the staged interval, and the kernel link VA starts at `0xffffffff80000000`. The new page walker checks **every** page of those mappings at entry and settle. Their PFN intersection is empty. The staged alias is supervisor direct-map backing, seen under a 1 GiB leaf on BIOS A; its presence or access permissions say nothing about last use. The kernel VA maps distinct 4 KiB RX, RO/NX and RW/NX leaves for code, constants and writable image. The separate module is likewise hashed from physical memory and disjoint from both spans. Its original VFS mapping shares the module's PFNs, read-only and NX. No page is counted for a second mapping of the same backing.

| Consumer | Data, current owner and last established use | Independent runtime state / remaining requirement |
|---|---|---|
| Limine loader and early entry | ELF headers, load bytes, image discovery and handoff descriptor. The loader consumes the file before `_start`; [PMM/VMM setup](../../kernel/src/main.rs#L579) reads executable bases, linker bounds, memory map and HHDM response rather than file bytes. | Image, response objects and boot tables are separate. The exact per-loader retirement contract has not been established. |
| Boot configuration and input diagnostics | [Pre-SMP boot call](../../kernel/src/main.rs#L793) reads the file descriptor's command line; [input_diag](../../kernel/src/input_diag.rs#L15) parses it only in the enabled build. Limine itself consumes the config and paths before handoff. | Mode flags and capture state are stored in kernel objects. The descriptor/address/path/string observed at boot are distinct from the payload. No kernel reader of executable path or media identity was found. |
| Clock policy | [Post-SMP clock setup](../../kernel/src/main.rs#L887) is the final source-visible `executable_file().cmdline()` call. | [Configure](../../kernel/src/arch/x86_64/clock_event/selection.rs#L53) stores enum/atomic state; the string does not escape. Preserve it through the parser, including invalid/explicit override and feature branches. The witnessed ordinary command line was empty. |
| Runtime executable metadata, app and embedded resource reads | Linker symbols and embedded service/RAMFS arrays refer to the loaded image. [Bootstrap VFS loading](../../kernel/src/main.rs#L1121) reads the linked VFS ELF and allocates process backing. Runtime ELF loaders, VFS and RAMFS read their respective copies/slices. | Required linked arrays and live process mappings persist. RAMFS borrows immutable file slices; private writable overlays and process loads are separately accounted. No staged ELF data reader is involved. |
| Existing module initialization | [Module::load](../../kernel/src/boot_resources.rs#L23) uses `File::data()` on **ModulesRequest**, checks the range and publishes the archive pin. [Map publication](../../kernel/src/boot_resources.rs#L45) shares the archive with the original VFS. | The descriptor is needed at initialization; the archive stays live until its provider's ownership is explicitly retired. 05A/05C do not certify service replacement or performance parity. |
| Symbol resolution, diagnostics and crash reporting | [Kernel diagnostics](../../kernel/src/diagnostics.rs#L12) uses the loaded GNU build ID, linked strings, live CPU and clock state; exceptions log registers/PC. [Panic/OOM renderer](../../kernel/src/panic.rs#L201) can still follow `FB_REQ` on a fatal path. External symbol resolution uses the exact unstripped file. | Host companion and build ID are independent of the stage. Framebuffer metadata, panic output and emergency serial remain required. No guest walk of the original file's symbols or DWARF was found. Shutdown diagnostics were observed; no fault was induced in a qualified runtime guest. |
| Firmware discovery and other handoff | ACPI and SMBIOS use separate RSDP/SMBIOS responses; [ACPI lookups](../../kernel/src/arch/x86_64/acpi.rs#L475) can follow retained table addresses later, including power operations. SMBIOS copies public identity. MP response supplies CPUs and AP handoff; entry GDT and stacks are separate. | Keep HHDM response, CR3 tables, panic framebuffer graph, ACPI tables and CPU entry state under current contracts. None is inside the staged file. No blanket firmware or MP retirement follows from desktop or S5. |

A repository-wide search for `ExecutableFileRequest` and `executable_file()`, comparison of the request fields with the local Limine Rust wrapper, and review of loader, diagnostics, module and gated config paths found no kernel `File::data()` reader for the original executable. On the inspected branch the strongest source candidate for a named ownership boundary is **after clock configuration returns**. That boundary covers the known descriptor use; the file payload is only known to be required by the loader before entry. Neither is an enforced retirement point: the static request still makes a typed descriptor and raw payload address reachable. The measurements independently establish residency and span exclusivity, not an absence of all readers, late dereferences or exceptional execution in every supported build. Preserve descriptor/path/command-line pages and verify an explicit loader/kernel contract, reference freeze, whole-PFN exclusivity, map and allocator accounting, and negative/exception path validation before any implementation. An unknown unrelated object outside the staged span does not invalidate the staged span attribution.

## Residual BIOS type 5

The fresh witness used the exact historical 04B map for this classification. The other repeated A run can differ by four loader pages. Start from the historical 175 PFNs after subtracting staged file, stacks, live/entry tables and previously sampled response pages. No range is inferred free from zero bytes or a firmware label.

| Classification | Pages | Evidence and limit |
|---|---:|---|
| Entry GDT, initialization object | 1 | BSP GDTR at entry names 56 bytes within PFN 21. At settle BSP GDTR points into the kernel image. Does not prove retirement on all cores. |
| Framebuffer response descendants | 5 | Physical EDID, framebuffer descriptor, pointer arrays and referenced mode records, deduplicated and intersected with the original residual. The descriptor is on a runtime panic path. This identifies touched pages, without claiming every byte exclusively belongs to those objects. |
| Unresolved | **169** | Six of these are consistent with unused allocation capacity of the v8 reference's 1,024-entry map and pointer arrays, based on the observed aligned addresses and 24-byte entry stride. Exact loader build/allocator provenance is insufficient to promote them. |
| **Historical residual** | **175** | Six newly attributed, no savings credited. |

The BIOS reference reserves low-memory loader code/BSS and uses type 5 for page-rounded loader objects, configuration, private map copies, scratch and initialization bookkeeping. This gives plausible sources for the residual low and high runs; it is not an allocation trace for the measured loader. No additional whole page was assigned solely to alignment or to internal bookkeeping. In particular A's 3,088-byte stage tail is already in the staged allocation and cannot explain a residual page. All 169 unresolved pages and the six newly attributed pages stay outside the staged recovery ceiling.

## Conservation and native observation

The entry map is stable within each measured guest. Count the configured RAM aliases once; firmware reservations partially intersecting RAM charge the touched page once (the BIOS mixed EBDA page includes 3,072 bytes absent from the map). A physical address aperture outside configured RAM is not resident. The table is exact pages. `PMM used` already contains the loaded kernel image and managed boot/runtime allocations. `Staged` and `other loader` partition type 5; the archive pin is separately outside PMM. Blank or failed checkpoints are indexed explicitly in the ledger.

| Exclusive configured RAM disposition at settle | BIOS A 2 GiB (04B) | OVMF A 2 GiB (04B) | OVMF A 1 GiB (04C) | BIOS C 2 GiB (04B) | BIOS D 2 GiB (04B) | BIOS D 512 MiB (04B peak run) |
|---|---:|---:|---:|---:|---:|---:|
| PMM free | 297,636 | 296,080 | 33,936 | 389,393 | 406,760 | 13,544 |
| PMM used | 149,992 | 149,994 | 149,994 | 81,833 | 64,465 | 64,465 |
| Archive pin | 0 | 0 | 0 | 21,921 | 21,921 | 21,921 |
| Staged ELF | 75,655 | 75,655 | 75,655 | 30,217 | 30,218 | 30,218 |
| Other loader | 869 | 944 | 944 | 788 | 788 | 788 |
| Firmware reserved in RAM | 55 | 983 | 983 | 55 | 55 | 55 |
| ACPI reclaim-labelled | 0 | 18 | 18 | 0 | 0 | 0 |
| ACPI NVS | 0 | 517 | 517 | 0 | 0 | 0 |
| Absent RAM offsets | 81 | 97 | 97 | 81 | 81 | 81 |
| Bad, framebuffer inside RAM, usable above PMM cap | 0 | 0 | 0 | 0 | 0 | 0 |
| **Configured** | **524,288** | **524,288** | **262,144** | **524,288** | **524,288** | **131,072** |
| **PMM capacity** (subtotal) | **447,628** | **446,074** | **183,930** | **471,226** | **471,225** | **78,009** |
| **RAM outside PMM** (subtotal) | **76,660** | **78,214** | **78,214** | **53,062** | **53,063** | **53,063** |
| **Unknown page balance** | **0** | **0** | **0** | **0** | **0** | **0** |

In historical A, managed used plus loader (no pin) is **226,516 PFNs / 884.83 MiB** of nonfree OS/loader physical backing; firmware and hidden backing are accounted separately. In C it is **134,759 PFNs / 526.40 MiB** including the pin. These totals are separate views from Tasks Monitor. [Its RAM header](../../services/sunlight-tasks/src/main.rs#L1515) uses `PMM used + measured archive pin` over `PMM capacity + pin`; `Free` is PMM free. `Installed` is the telemetry Limine RAM-like sum, `Reserved` is the firmware/map statistic including some non-RAM address space, and `retained=0` refers to the absent archive pin. The type-5 staged file is currently outside that used/capacity view. Returning a staged PFN in a future design increases capacity and free at import; it does not directly reduce previously reported resident use.

Fresh KVM2 boots used disposable fixture copies, 1280×800 VirtIO GPU 2D and matching symbol companions. A was sampled on PC BIOS 2 GiB and Q35 OVMF 1 GiB; D at BIOS 512 MiB extends the historical experimental path. Existing BIOS 1 GiB, OVMF 2 GiB and module 2 GiB runs are retained as independent controls. At entry there is no PMM census; initial usable, loaded and stage spans are reconstructed from live responses. Post-entry sample pairs are managed **used / free** PFNs. Serial-triggered samples can lag the marker, especially around SMP. The shutdown sample uses an **existing ACPI S5 function entry breakpoint after VFS settlement**, resumes the unchanged code, then requires guest S5 and QEMU exit 0. There is no post-poweroff allocator.

| Phase | BIOS A 2 GiB | OVMF A 1 GiB | BIOS D 512 MiB | BIOS B 2 GiB, rebuilt | BIOS A 2 GiB, rebuilt control |
|---|---:|---:|---:|---:|---:|
| Entry: image / usable before PMM | 78,669 / 368,963 | 78,669 / 105,261 | 33,232 / 44,777 | 78,607 / 369,083 | 78,606 / 369,085 |
| First post-SMP sample | 82,783 / 364,849 | 108,168 / 75,762 | 37,347 / 40,662 | 109,360 / 338,330 | 110,843 / 336,848 |
| VFS namespace ready | 110,906 / 336,726 | 111,956 / 71,974 | 41,298 / 36,711 | 109,402 / 338,288 | 112,415 / 335,276 |
| Desktop ready | 148,991 / 298,641 | 148,993 / 34,937 | 63,464 / 14,545 | 131,555 / 316,135 | 148,923 / 298,768 |
| Settled | 149,992 / 297,640 | 149,994 / 33,936 | 64,465 / 13,544 | 132,556 / 315,134 | 149,924 / 297,767 |
| Terminal visible and successful FAT `cksum` | 156,249 / 291,383 | 156,251 / 27,679 | 69,721 / 8,288 | 137,805 / 309,885 | 156,174 / 291,517 |
| VFS settled, pre-S5 | 156,249 / 291,383 | 156,251 / 27,679 | 69,721 / 8,288 | 137,805 / 309,885 | 156,174 / 291,517 |
| Guest S5 and QEMU exit | pass | pass | pass | pass | pass |

The earlier Calculator boots reached a real window but did not supply an app reap or S5 receipt from that automation. Those partial observations remain separate from the Terminal read and shutdown runs. The ledger records sampled maxima; none is a claim of continuous all-owner boot high-water.

The rebuilt embedded pair reduces settled managed use by 17,368 PFNs (67.84 MiB) with demand stacks; settled free rises by 17,367 because this run's managed capacity is one page smaller. This is an independent same-source comparison. The historical four-cell [05A matrix](sunlight-memory-05a.md#savings-reconciliation) also observed separate stack and packaging effects in its own frozen release. Its totals are not used to estimate pre-entry ELF backing.

## Packaging interaction and low-memory feasibility

The matched frozen 2 GiB BIOS **A → C** control decomposes the observed gain without using a different release's totals. The staged file falls by **45,438 PFNs (177.49 MiB)**; the resident image separately falls by 45,438 PFNs. VFS private backing is 23,577 → 856 PFNs (−22,721); the new pin costs 21,921 PFNs. The 22,719 PFN embedded RAMFS carve is inside the old image, so it is already represented. 05A's bridge explains a kernel seed copy, nested service copy and running VFS seed without adding the VFS file size again. Other tracked classes cancel in the measured pair.

| Disjoint contribution or derived metric | A · ordinary | C · module eager | A → C |
|---|---:|---:|---:|
| Staged file | 75,655 | 30,217 | −45,438 |
| Other type 5 | 869 | 788 | −81 |
| Live image (subset of PMM) | 78,669 | 33,231 | −45,438 |
| Private VFS frames (subset of PMM) | 23,577 | 856 | −22,721 |
| Archive pin | 0 | 21,921 | +21,921 |
| **Tracked resident** (PMM used + pin) | **149,992** | **103,754** | **−46,238 (180.62 MiB)** |
| **OS/loader backing at settlement** (tracked resident + type 5) | **226,516** | **134,759** | **−91,757 (358.43 MiB)** |
| PMM capacity | 447,628 | 471,226 | +23,598 |
| PMM free | 297,636 | 389,393 | +91,757 |

The 180.62 MiB tracked saving has **no PFN overlap** with the staged-file allocation. Packaging removes some future staged opportunity at the same time that it removes tracked duplicates: the maximum remaining staged candidate after C is **30,217 PFNs / 118.04 MiB**, after D **30,218 PFNs / 118.04 MiB**. Do not add the 295.53 MiB A ceiling to the 358.43 MiB measured free gain. An equivalent same-map conditional model for C is 389,393 available + 30,217 eligible if separately proven = **419,610 PFNs** (A without packaging would be 297,636 + 75,655 = **373,291**). Those are arithmetic scenarios only.

At 512 MiB BIOS, the independent firmware probe reports **536,321,024 usable bytes** (130,937 full pages and 3,072 bytes). The sum below gives a necessary coexistence floor for the present loader path, with 4 KiB rounding. Bootloader placement, contiguous allocations and temporary peak can require more. The handoff rows are observations, not a derived minimum usable RAM threshold.

| Profile | Staged file | Live image | Archive | Coexistence floor (PFNs) | 512 MiB evidence |
|---|---:|---:|---:|---:|---|
| A | 75,655 | 78,669 | 0 | **154,324** | Fails in Limine `elf64_load` before kernel entry; floor exceeds available complete pages even before loader overhead. |
| B | 75,593 | 78,607 | 0 | **154,200** | No 512 MiB retry needed to show the current artifact exceeds the same floor. Demand stacks are a post-entry change. |
| C | 30,217 | 33,231 | 21,921 | **85,369** | Successful handoff with 788 other type-5 pages (86,157 total), then eager stack/application pressure. 04B reported 203 free pages at a desktop sample and no accepted S5 in that run. |
| D | 30,218 | 33,232 | 21,921 | **85,371** | Successful handoff; representative 04B map adds 784 type-5 pages (86,155 total). The 04B peak run had 788 and recorded 13,543 minimum free pages through the sampled idle interval. Desktop, bounded application activity and S5 have independent receipts. |

The embedded artifact needs to shed **over 91 MiB** from these simultaneous allocations to cross 512 MiB even before loader overhead. External packaging reduces the coexistence floor sharply and buys pre-entry room; demand stacks primarily reduce later committed frames. Outer stripping of the existing files can at best save a few pages. Returning pages after either named kernel boundary cannot fix failure at the earlier Limine allocation. The 04B module D boot/idle low-water (64,466 managed used, plus the 21,921 pin and 31,006 loader pages) gives **117,393 pages** of OS/loader backing at that measured watermark; the ordinary 2 GiB and module matched phases give sampled peaks only. The later application samples serve a different high-water question. Neither these peaks nor the earlier 05C reader peaks establish a continuous pre-entry maximum or an arbitrary app concurrency guarantee.

## Future choices and decisions

| Strategy | Peak/settled effect, diagnostics and prerequisites |
|---|---|
| A · Retain current behavior | Zero benefit. Keeps current guest mappings, reports, startup and exact host symbol pairing. Lowest complexity. |
| B · Reduce non-runtime packaging content | Split debug is already done and avoids staging roughly 16.9 MiB of companion data per kernel. The **existing** ordinary file has 7,450 bytes outside PT_LOAD (at most two staged PFNs if all were removable); they include required headers. No loaded-image or tracked-use reduction follows. Preserve build ID and match load hashes and host symbols; validate BIOS/EFI loader requests and nested payload contracts before proposing more. |
| C · Existing external resource module | Measured stage, tracked and free changes are the A/C comparison above; 85.63 MiB pinned. Helps before entry. Requires synchronized archive/ISO assets and existing initialization contract; preserve host symbols and boot paths. 05C random-read and concurrent throughput gates plus replacement ownership remain open. |
| D · Explicit lifecycle transfer | Up to 295.53 MiB A or 118.04 MiB module as a **conditional staged-only** capacity increase; no impact on pre-entry coexistence or tracked used at the instant of future import. Requires a loader/consumer contract, bounded exact PFN allowlist, descriptor isolation or invalidation, audit of AP/exception/runtime readers, and verified import failure/rollback and accounting. No authority to reclaim type 5 wholesale. |
| E · Retain only required runtime metadata | Combines naturally with D; not an additive saving. Keep build ID, HHDM, live tables, framebuffer panic graph and firmware state, and retain or explicitly copy only the boot metadata with consumers. Cost of any copied representation and newly needed frames must be measured. More maintenance than B, with lifetime/API, boot variation and diagnostic validation requirements. |

| Decision | Result |
|---|---|
| 1. Staged ELF ownership attribution | **Established in witnessed boots.** Physical file, runtime image and module PFNs are distinct. |
| 2. Runtime lifetime qualification | **Source boundary located; explicit retirement unqualified.** Known boot config reads end at clock configuration; the response remains reachable. |
| 3. Boot artifact size optimization readiness | **Ready for bounded packaging analysis.** Split symbols already work. Material further gains require payload-specific evidence and parity. |
| 4. Future physical reclamation readiness | **Hold implementation.** Zero confirmed eligible pages. Staged PFNs are a conditional upper bound only; active tables, response objects, stacks and unknown pages are excluded. |
| 5. Resource module interaction | **Separate deltas reconciled.** Live/pinned saving excludes staged pages, and the smaller stage is the only remaining conditional staged budget in module mode. 05C hold remains. |
| 6. Low-memory boot opportunities | **Shrink coexistence before entry; qualify runtime headroom separately.** Module and demand remain experimental selectors. |
| 7. Independent Display heap readiness | **Ready for an opt-in investigation only.** [MEMORY-03](sunlight-memory-03.md#tty-and-display) saw 2,046 wholly free pages in an 8 MiB private heap at idle, separate from scanout and shared mappings. Establish service peak under overlap, resize and churn, exhaustion/settlement, and latency parity before claiming savings. 04A saved zero settled kernel heap PFNs and does not qualify Display. |

No production source, configuration, allocator, page table or diagnostic behavior was changed. No pages were returned, and there is no commit or push.
