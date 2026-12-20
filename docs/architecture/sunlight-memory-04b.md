# SUNLIGHT-MEMORY-04B: Boot memory ownership and physical address space

December 20, 2026 · source base `1c95445cb`. The historical **76,524 pages / 298.92 MiB** are Limine type 5 in the ordinary 2 GiB BIOS boot. **75,655 pages / 295.53 MiB** of that range hold the original stripped executable file, independently hashed in guest physical memory at kernel entry and again at the settled desktop. This is separate from the **78,669 pages / 307.30 MiB** of loaded image already charged to PMM. The type-5 audit identifies another 694 pages; **175 pages / 0.68 MiB** remain unresolved at object level. No pages were reclaimed.

The [machine ledger](sunlight-memory-04b-results.json) contains exact bytes, half-open physical spans, all sampled phases and failed attempts. The frozen [04](sunlight-memory-04.md) artifacts, [04A](sunlight-memory-04a.md) heap evidence, [05A](sunlight-memory-05a.md) accounting correction and [05C](sunlight-memory-05c.md) resource performance hold remain in effect. The audit did not rebuild or patch the production kernel, services, firmware or loader. Evidence and local host tools are under `target/memory-04b/`.

## System memory conservation

A page is 4,096 bytes. Numbers in paired cells are **exact pages / MiB** rounded to two decimals. The configured domain comes independently from QEMU's `pc.ram` backing aliases (including the hidden legacy backing), cross-checked against `-m`. It does not extend through the PCI hole to the maximum reported address. The reducer intersects byte ranges before assigning PFNs. In BIOS, one page contains 1,024 bytes of EBDA reservation and 3,072 bytes absent from the map. That page is charged once, to the firmware-touched row. The JSON preserves the exact byte split.

| Disjoint configured RAM disposition at settle | PC BIOS, ordinary | Q35 OVMF, ordinary |
|---|---:|---:|
| PMM free, available for allocation | 297,636 / 1,162.64 | 296,080 / 1,156.56 |
| PMM used including loaded kernel | 149,992 / 585.91 | 149,994 / 585.91 |
| Archive pin outside PMM | 0 / 0.00 | 0 / 0.00 |
| Limine type 5 | 76,524 / 298.92 | 76,599 / 299.21 |
| Type 1 touching configured RAM | 55 / 0.21 | 983 / 3.84 |
| ACPI reclaimable (type 2) | 0 / 0.00 | 18 / 0.07 |
| ACPI NVS (type 3) | 0 / 0.00 | 517 / 2.02 |
| Bad RAM (type 4), framebuffer in RAM, usable above PMM ceiling | 0 / 0.00 | 0 / 0.00 |
| Configured RAM backing absent from the map, excluding the mixed page | 81 / 0.32 | 97 / 0.38 |
| **Configured total** | **524,288 / 2,048.00** | **524,288 / 2,048.00** |
| Unexplained configured or managed page balance | **0** | **0** |

Derived totals overlap the rows above. BIOS manages **447,628 / 1,748.55** and has **76,660 / 299.45** outside PMM; OVMF manages **446,074 / 1,742.48** and has **78,214 / 305.52** outside PMM. Separately, the Limine RAM-like domain (types 0, 2–6) is **524,152 / 2,047.47** and **523,208 / 2,043.78**. It excludes type 1 and type 7. That explains the historical BIOS **136-page / 0.53 MiB** difference between configured and RAM-like; those pages were never part of the 298.92 MiB. In BIOS the 81 full absent pages are PFN zero and the 320 KiB legacy window at `0xa0000..0xf0000`. OVMF omits PFN zero and `0xa0000..0x100000`. They are configured backing offsets hidden or withheld by the platform, not an allocation to the desktop. In particular the architectural VGA/ROM windows themselves are device/firmware address space.

| Limine inventory at kernel handoff, held stable across sampled initialization | PC BIOS pages / MiB | Q35 OVMF pages / MiB |
|---|---:|---:|
| 0 · usable, initial PMM free | 368,959 / 1,441.25 | 367,405 / 1,435.18 |
| 1 · reserved, all address space | 122 + 1,024 B / 0.48 | 67,547 / 263.86 |
| 1 · exact byte intersection with configured RAM | 54 + 1,024 B / 0.21 | 983 / 3.84 |
| 1 · outside configured RAM | 68 / 0.27 | 66,564 / 260.02 |
| 2 · ACPI reclaimable | 0 / 0.00 | 18 / 0.07 |
| 3 · ACPI NVS | 0 / 0.00 | 517 / 2.02 |
| 4 · bad or unavailable | 0 / 0.00 | 0 / 0.00 |
| 5 · bootloader reclaimable, by protocol label | 76,524 / 298.92 | 76,599 / 299.21 |
| 6 · executable and modules | 78,669 / 307.30 | 78,669 / 307.30 |
| 7 · framebuffer aperture, outside configured RAM | 1,000 / 3.91 | 1,000 / 3.91 |

No unrecognized Limine type appeared. Firmware/platform address space outside the configured backing includes legacy ROM and VGA aliases, PCI BARs, APIC/I/O APIC MMIO, and on Q35 the 256 MiB PCIe ECAM and 4 MiB flash windows. The raw QEMU memory trees show more regions than the Limine inventory. Device aliases, containers and unmapped holes do not enter the physical RAM sum. Reported type 1 outside the RAM aliases and the type-7 aperture are disjoint in these maps. BIOS framebuffer starts at `0xfd000000`; OVMF starts at `0x80000000`. Both advertise 1280×800, 32 bpp, pitch 5,120. The later VirtIO scanout uses a different RAM-backed resource; its 1,000 RAM pages and associated mappings are already inside the managed census.

The **pre-Limine firmware** observations used the same virtual devices and a disposable diagnostic CD. SeaBIOS INT 15h E820 type 1 provides **524,153 / 2,047.47** usable pages at 2 GiB; subtracting the post-Limine 368,959 usable pages gives 155,194, exactly the BIOS type-5 plus image pages **plus PFN zero**. Raw E820 reserves the EBDA tail, BIOS ROM range, top-of-low-RAM firmware/ACPI range, and two above-RAM apertures; SeaBIOS supplies ACPI even though handoff has no separate type-2/3 entries. The OVMF probe independently captured EFI GetMemoryMap before ExitBootServices: **509,565 / 1,990.49** conventional pages, 13,088 / 51.13 of Boot Services code/data, 838 / 3.27 of Runtime Services code/data, 38 / 0.15 of probe/loader code, 128 / 0.50 reserved inside the aliases, and the same 18 ACPI reclaimable and 517 ACPI NVS pages. The raw map also reports reserved and MMIO outside the aliases. The EFI application itself changes some descriptors, and the loader reuses some Boot Services pages after ExitBootServices. Raw EFI conventional and final Limine usable are separate observations, with no assumed per-descriptor identity. The fresh OVMF arm has 1,554 fewer managed and 1,556 fewer free pages than BIOS. Those differences describe the firmware **and machine** combination; they are not optimization results.

## PMM admission and initialization phases

[Kernel entry](../../kernel/src/main.rs) reads the Limine inventory and computes the linker image span from the executable physical/virtual bases; [PMM init](../../kernel/src/memory/pmm.rs) marks every slot busy and admits type 0 below PFN 4,194,304 (absolute physical address 16 GiB). It rounds outward to containing pages, then separately marks image pages allocated. The image is added once even if already in the usable set. Measured usable entries are page-aligned, mutually disjoint, and disjoint from the image. There is no minimum admitted region greater than a page: the smallest usable OVMF extent has one page, BIOS 75. OVMF has 15 usable extents versus two at 2 GiB BIOS. Neither fragmentation nor alignment clipped a usable page in this cohort. Firmware padding and unlisted regions were never candidates for import. Image rounding includes the last partial page; BIOS staged-file rounding adds 3,088 bytes on its last page. These bytes are not separate backing pages. PMM admission assumes a valid normalized boot map; these observations do not qualify malformed input.

VMM adopts the Limine CR3 and HHDM. The allocator bitmap (512 KiB) and owner vector (16 MiB) occupy **4,224 pages / 16.50 MiB** already inside the image; fixed support for the entire PFN domain costs the same at every tested RAM size. Explicit early reservations include the image itself, excluded firmware/bootloader ranges, module pin and existing device apertures. A separate **4,096 pages / 16.00 MiB** eager kernel heap is allocated before other normal allocation contexts, then other kernel and user owners consume PMM leaves. The 04A pilot is excluded from these production images. A physical allocation, a mapping of that allocation and any alias from HHDM or a process are different observations of the same PFN.

| Ordinary BIOS 2 GiB phase | Managed used pages / MiB | PMM free pages / MiB | Evidence |
|---|---:|---:|---|
| Kernel entry, before PMM | — | — | Hardware breakpoint, exact Limine ranges and initial CR3; allocator not initialized |
| End of import, before heap | 78,669 / 307.30 | 368,959 / 1,441.25 | Exact reconstruction from entry map and image, checked against rounded boot serial |
| First post-SMP observation | 82,788 / 323.39 | 364,840 / 1,425.16 | Paused bitmap and class owners |
| Login ready | 111,438 / 435.30 | 336,190 / 1,313.24 | Paused bitmap and class owners |
| Desktop ready | 148,991 / 582.00 | 298,637 / 1,166.55 | Paused bitmap and class owners |
| Settled desktop | 149,992 / 585.91 | 297,636 / 1,162.64 | Paused bitmap, owners, page walk and published telemetry |

The exact same map and managed capacity are observed through settlement; runtime allocations move pages only between free and used. The full JSON includes firmware, stage maps, module-specific serial checkpoints between PMM import and session startup, plus fresh 512 MiB allocator high-water. The observation triggered by a serial marker can be slightly later than the message on another core. S5 is observed by guest serial and QEMU exit; there is no allocator sample after power off.

## Boot resources and owner lifetimes

At the Limine executable-file response, the physical address and length point into type 5. QMP read the full declared range at entry and at desktop. The hash and content length match the frozen stripped ELF in both firmware arms and all three 2 GiB resource configurations. Those bytes are not the runtime executable mapping. The binary measured by 04 and this audit is identical, and the witness A's entry ranges match 04's historical settled map byte for byte.

| Type-5 subrange or PFN union | A · embedded eager BIOS | B · module eager BIOS witness | C · module demand BIOS witness | A · OVMF witness |
|---|---:|---:|---:|---:|
| Original executable file backing | 75,655 / 295.53 | 30,217 / 118.04 | 30,218 / 118.04 | 75,655 / 295.53 |
| BSP 1 MiB entry stack | 256 / 1.00 | 256 / 1.00 | 256 / 1.00 | 256 / 1.00 |
| AP 1 MiB loader stack, from v8 private MP field | 256 / 1.00 | 256 / 1.00 | 256 / 1.00 | 256 / 1.00 |
| Entry or live kernel page tables in type 5 | 165 / 0.64 | 76 / 0.30 | 76 / 0.30 | 165 / 0.64 |
| Sampled response/descriptors, exclusive PFNs touched | 17 / 0.07 | 18 / 0.07 | 18 / 0.07 | 17 / 0.07 |
| Other loader pages still unclassified by object | 175 / 0.68 | 175 / 0.68 | 178 / 0.70 | 250 / 0.98 |
| **Type-5 total** | **76,524 / 298.92** | **30,998 / 121.09** | **31,002 / 121.10** | **76,599 / 299.21** |

The BSP stack extent comes from RSP at the hardware breakpoint and the existing 1 MiB request. The AP extent uses the x86 v8 loader source's private `mp_info.reserved` stack-top convention, confirmed as a distinct aligned type-5 span in the live response. It is not a portable protocol field for kernel use. The BSP initially executes on the loader stack. The AP immediately switches to the static kernel stack from `extra_argument`; the observed MP completion proves the normal startup path, not every exceptional or later CPU transition. There is no independently certified retirement boundary. The page table union includes 160 type-5 pages still reachable from the ordinary live kernel root and five additional entry-walk pages. A later process can use a shared upper half; reachability does not multiply the physical charge. An HHDM leaf pointing at the staged bytes does not establish an outstanding data consumer.

| Owner or object | Current backing and verified lifetime |
|---|---|
| Kernel executable image and embedded resources | Type 6 charged to PMM-used. Text/data/BSS, metadata, static AP/idle/exception stacks and linked resource arrays are present for the kernel lifetime. Runtime application and VFS loads can allocate separate PMM leaves. They are not the staged ELF. |
| Original boot ELF file | Type 5, still byte-identical at settle. From source it is used by Limine for loading and exported as part of the executable-file response. The two ordinary kernel call sites read `cmdline()` from that descriptor; no kernel consumer of `data()` was found on the audited path. The descriptor, path and command line are separately located. `retained=0` in ordinary boot accounting describes the archive pin field only. |
| Boot resource module / existing pinned archive | One `SUNRES01` payload, 89,785,609 bytes file / 21,921 pages / 85.63 MiB backing. Type 6 outside PMM; the kernel validates the span and shares the same immutable PFNs read-only/NX with the original VFS. There is no demonstrated last-owner transfer or recovery if VFS is replaced. The pin is counted exactly once by the 05A correction. |
| RAMFS and seed data | Kernel compatibility root and runtime VFS root have distinct lifetimes. Static immutable slices are borrowed, with private writable overlays as required. A has 22,719 PFNs carved from image display accounting, plus separate VFS process backing already under managed ownership. The module has no equivalent image carve. 05A's distinct repeated payload investigation is inside these same physical domains. |
| HHDM response, address/map data and other Limine responses | The initial map/placement are consumed by PMM (the module path also validates its span). HHDM response is read long after startup by telemetry, MM, scheduling and syscall paths. FB response is used during boot/display setup and remains a panic fallback. MP info is used through AP handoff. Sampled response/descriptor pages are charged as a union; unread response subobjects and free space on these pages remain unseparated. |
| Firmware objects | ACPI roots/table addresses remain reachable via the ACPI subsystem and runtime table lookup; ACPI NVS is a firmware reservation. BIOS uses RSDT with its table range inside firmware-reserved backing; OVMF uses XSDT and reports explicit ACPI reclaim/NVS. SMBIOS parsing reads mapped tables during init and publishes copied public identity and processor information. No blanket firmware table release follows from boot, cached fields or label. |
| Early transients and permanent exclusions | PMM allocations and heap objects for early bootstrap, ELF work, and copied configuration follow existing allocator lifetimes; freed heap blocks stay physically backed. PFN zero, legacy hole, firmware reservations, framebuffer and device apertures are excluded independently of those allocations. Type-5 residual covers unsplit loader state, scratch and allocation/alignment slack; the map does not establish their individual sizes or lifetimes. |

## RAM scaling and packaging controls

All runtime rows use the frozen MEMORY-04 variants, KVM with two vCPUs, the 1280×800 VirtIO 2D desktop and eager kernel heap. Both disks start as disposable copies of the same masters with isolated writes. The kernel column is image + kernel heap + core/stack classes + generic managed frames; it excludes user leaves and page tables and is a subset of used. At 768 MiB ordinary, the table reports a **login** sample (bracketed); further service startup hit real `NoMemory` errors and the session gate did not pass. At 512 MiB ordinary the visual retry shows Limine's `elf64_load` high-memory allocator panic before kernel entry; no final map or allocator exists to report. The raw 512 MiB E820 observation has **130,937 / 511.48** usable and 55 firmware-touched pages in the configured span. Even without loader metadata, A's staged and loaded images require 154,324 pages / 602.83 MiB concurrently.

| BIOS configuration | PMM managed | Outside PMM | Type 5 | Kernel | Tracked desktop | PMM available | Boot / guest shutdown |
|---|---:|---:|---:|---:|---:|---:|---|
| Ordinary 512 MiB | — | — | — | — | — | — | Loader allocation failure / none |
| Ordinary 768 MiB | 119,948 / 468.55 | 76,660 / 299.45 | 76,524 / 298.92 | [82,796 / 323.42] | — | [8,518 / 33.27] | Login only, service OOM / none |
| Ordinary 1 GiB | 185,486 / 724.55 | 76,658 / 299.45 | 76,522 / 298.91 | 82,796 / 323.42 | 149,992 / 585.91 | 35,494 / 138.65 | Desktop / S5 |
| Ordinary 2 GiB (A) | 447,628 / 1,748.55 | 76,660 / 299.45 | 76,524 / 298.92 | 82,796 / 323.42 | 149,992 / 585.91 | 297,636 / 1,162.64 | Desktop / S5 |
| Ordinary 4 GiB | 971,916 / 3,796.55 | 76,660 / 299.45 | 76,524 / 298.92 | 82,798 / 323.43 | 149,994 / 585.91 | 821,922 / 3,210.63 | Desktop / S5 |
| Ordinary 8 GiB | 2,020,496 / 7,892.56 | 76,656 / 299.44 | 76,520 / 298.91 | 82,798 / 323.43 | 149,994 / 585.91 | 1,870,502 / 7,306.65 | Desktop / S5 |
| Module eager 2 GiB (B) | 471,226 / 1,840.73 | 53,062 / 207.27 | 31,005 / 121.11 | 37,358 / 145.93 | 103,754 / 405.29 | 389,393 / 1,521.07 | Desktop / S5 |
| Module demand 2 GiB (C) | 471,225 / 1,840.72 | 53,063 / 207.28 | 31,006 / 121.12 | 37,359 / 145.93 | 86,386 / 337.45 | 406,760 / 1,588.91 | Desktop / S5 |
| Module eager 512 MiB | 78,010 / 304.73 | 53,062 / 207.27 | 31,005 / 121.11 | 37,358 / 145.93 | 99,728 / 389.56 | 203 / 0.79 | Desktop, pressure / no S5 receipt |
| Module demand 512 MiB | 78,013 / 304.74 | 53,059 / 207.26 | 31,002 / 121.10 | 37,359 / 145.93 | 86,386 / 337.45 | 13,548 / 52.92 | Desktop / S5 |
| Module demand 768 MiB | 143,549 / 560.74 | 53,059 / 207.26 | 31,002 / 121.10 | 37,359 / 145.93 | 86,386 / 337.45 | 79,084 / 308.92 | Desktop / S5 |

BIOS type-1 firmware intersection is 222,208 bytes / 55 touched pages in every row with a handoff. Module rows have 21,921 extra type-6 pin pages; A has zero. All verified S5 rows include VFS settlement. The 4 and 8 GiB runs manage **262,144 / 1,024.00** and **1,310,720 / 5,120.00** pages above 4 GiB. Low RAM ends at 3 GiB in the high profiles; QEMU remaps the balance starting at 4 GiB. Nothing in the tested maps lies above the absolute 16 GiB PMM limit. The 4 GiB address is neither an allocation cutoff nor the installed-RAM total. Above the actual ceiling, the supported behavior is exclusion of such usable ranges from PMM; capacity near 16 GiB nominal may already lose remapped high RAM. No unmeasured capacity increase is credited.

The ordinary outside-PMM cost is essentially fixed from 768 MiB to 8 GiB (four-page span), as are firmware exclusions and metadata. Boot allocation placement and page table layout cause a few pages of variation even in matched 2 GiB witness boots. At 2 GiB the module changes loaded type-6 image from 78,669 to 33,231 pages, adds 21,921 pin pages, and reduces type 5 by 45,519 pages in the normal B run. The exact staged-file component alone drops by 45,438 pages; that is part of the type-5 reduction. **A → B:** tracked use falls by 46,238 pages / 180.62 MiB; managed total rises by 23,598 pages / 92.18 MiB; measured free rises by 91,757 pages / 358.43 MiB. These are different projections of the same measurements. In the full conservation sum, the tracked reduction plus the type-5 reduction equals the free gain, because other exclusions are constant; do not add the pin saving, kernel image drop, RAMFS charge, tracked drop, or the resulting free increase as independent opportunities. **B → C:** tracked use falls by 17,368 pages / 67.84 MiB; the one-page type-5 change in those two runs is within boot placement noise. 05C's read regressions still block production activation of the archive.

## Reporting and 512 MiB headroom

The audit decoded the existing settled telemetry record from frozen QMP captures and verified the layout with the matching ELF. PMM count and raw map values agree with the published managed, installed and reserved fields. A published free value is tied to a telemetry generation; the JSON records its difference from the independently frozen bitmap if allocations moved in between. Each view answers a different question:

| View | Definition and practical interpretation |
|---|---|
| `memoryctl` Installed | Sum of Limine types 0, 2–6. BIOS 524,152 pages; OVMF 523,208. It excludes even type-1 bytes inside the configured span. |
| `memoryctl` Usable / Managed | Both use PMM managed bytes, including the reserved image. Firmware usable (raw E820 or EFI conventional) and type-0 usable must be taken from their maps. |
| `memoryctl` Reserved | The current source sums type 1 + bad, including non-RAM addresses. BIOS 500,736 B (displays 0 whole MiB); OVMF 276,672,512 B (displays 263 MiB). It does not cover all RAM outside PMM. It is neither a RAM-only charge nor a term to subtract from Installed. |
| `memoryctl` Managed used / Free, pin | Used = managed minus free. The archive is named separately and added to tracked residency. Static RAMFS carved from the image and logical ZRAM do not create additional physical usage. |
| Tasks Monitor / `sunlight-top` | With valid accounting, numerator = PMM used + measured pin; denominator = PMM managed + measured pin. For A: 149,992 / 447,628 pages; B: 103,754 / 493,147; C: 86,386 / 493,146. The pin cancels in available space. These totals deliberately do not include the uncharged loader and firmware ranges; fallback is the legacy telemetry pair. The current UI formats/rounds its own sample; this audit compared the underlying published fields, with no claim of simultaneous GUI/TUI observations. |

In the successful 512 MiB module/demand run, Limine RAM-like inventory is **130,936 / 511.47**; only **78,013 / 304.74** are in PMM, including the loaded image. The **53,059 / 207.26** pages outside PMM comprise 31,002 loader pages, 21,921 pin pages, 55 firmware-touched and 81 unlisted pages. A separate native repeat read the existing `BOOT_MIN_FREE` watermark at each phase: in that boot PMM had **78,009 / 304.72**, the minimum before settled capture was **13,543 / 52.90** free and the boot-to-settle peak was **64,466 / 251.82** managed-used, or **86,387 / 337.45** including the active module pin. This watermark starts at PMM initialization, and does not attempt to measure peak memory inside the loader before handoff. Both repeat and main demand run reached S5.

04A's app-capable 512 MiB repeat had 13,525 free pages at settle, 8,269 with Terminal, 2,193 with Files open on FAT media and 7,922 with Calculator while Terminal remained. Files and Calculator were observed visibly and reaped normally; VFS settled before S5. Its 75,822 / 296.18 managed-used pages with Files are a sampled app high, distinct from this audit's boot peak. A fresh eager 512 MiB boot had 203 / 0.79 free at settle (60 / 0.23 at the desktop-ready sample) and no S5 witness. Its frozen telemetry holds 326 / 1.27 physical ZRAM pages for 756 / 2.95 logical pages; the logical count is not extra RAM. The demand 512 MiB settled samples have zero ZRAM backing and logical storage. 05A separately saw 106 free eager and an ELF segment mapping failure; the earlier attempt had 479 free and could not cover the eager 512-page stack in addition to image and tables. A demand stack commits touched pages and thus leaves enough headroom for the bounded app sequence. Neither result guarantees arbitrary app concurrency. No service was removed or disabled for the comparison.

## Independently identified optimization opportunities

These are scoped to separately identified physical candidates. Amounts are bounds or measured spans. There is no category B (verified unused and safe to return) in this audit.

| Class and physical span, ordinary BIOS unless stated | Current owner, lifetime and accounting | Verified permanent requirement | Potentially recoverable and prerequisites | Complexity / compatibility |
|---|---|---|---|---|
| **C · ELF file:** 309,879,792 payload bytes in 309,882,880 backing bytes | Limine load input, still exported by the file response; type 5 | Required during load; no live payload reader found in the traced kernel paths | Up to 75,655 pages as an inspection bound. Prove last reader per boot build, preserve command line and descriptor graph, check whole PFN exclusivity, and establish an import contract. 0 confirmed. | Medium to high; BIOS/EFI and protocol revision risk |
| **C · bootstrap stacks:** 2,097,152 B across BSP/AP | Limine CPU entry, type 5; ordinary AP installs static kernel stack | Both required for entry; retirement not certified for both CPUs and failure paths | Up to 512 pages as a range bound; require per-CPU stack/exception/scheduler handoff witness and recovery/hotplug policy. 0 confirmed. | High; boot/interrupt risk |
| **C · free eager heap capacity:** 12,062,720 B in 2,945 wholly free pages at the prior audited snapshot | Kernel heap, inside 4,096 managed-used pages | Full backing required by current lock-held allocation contract | Snapshot bound only. 04A expanded back to full size and saved zero settled pages. Needs safe allocator metadata, reserve and rebacking design. | High; allocation and forward-progress risk |
| **C · Display private heap:** 8,388,608 B provisioned, 8,380,416 B in 2,046 wholly free pages in MEMORY-03 sample | Display service allocator, managed private; separate from scanout and SHM | Whole provision is current behavior; the snapshot alone does not establish a minimum | Run independent service heap peak and stress qualification. Do not count scanout again or carry idle whole pages as savings. | Medium; UI, allocation and latency compatibility |

Other classifications document current requirements and uncertainty:

| Class and physical span | Current owner, lifetime and accounting | Verified permanent requirement | Potentially recoverable and prerequisites | Complexity / compatibility |
|---|---|---|---|---|
| **D · active boot tables:** 655,360 B in known live type-5 table pages | Kernel CR3 and shared upper-half mappings | Required while the root and mappings are used | No direct release. A separate replacement and cross-core synchronization design would be needed. Five additional entry-table pages already lie in the table union and lack a certified last-use boundary. | High; boot, SMP and isolation risk |
| **D · module pin:** 89,788,416 B, module boot only | Kernel and original boot VFS; type 6 outside PMM | Required with the current provider | Zero while published. Any different provider/lifetime would be separate design, not a type-5 recovery. | High; file/app lifecycle and latency risk |
| **F · remaining unknown BIOS type-5 PFNs:** 716,800 B | Loader, handoff-related, or alignment; attribution unresolved | Unknown | No quantified candidate beyond the bound itself. Require object/range and alias lifetime evidence. | Unknown |

Outside that physical candidate list, **A** is naming the telemetry domains correctly (zero physical savings). **E** covers firmware and device reservations, legacy holes and non-RAM apertures; none are offered as candidates. Existing type-6 live image/metadata and still-read handoff objects are required by their current owners. The firmware case needs individual object lifetimes, not a blanket ACPI reclaim policy. Lower displayed usage changes a report. Importing an eligible idle page would enlarge PMM capacity and potentially increase its free pool, without shrinking the backing other owners use. Removing a live duplicate would reduce resident data only if the owner can safely discard it. Each would require independent evidence; this milestone performed none of those transitions.

| Decision | Result |
|---|---|
| 1. Outside-allocator accounting correctness | **Pass** for measured maps with configured-window intersection and explicit PFN conservation. UI `Reserved` is a mixed address-space statistic, not the outside-PMM total. |
| 2. Historical 298.92 MiB attribution | **Established at map level and predominantly by object.** 75,655 staged-file pages, 512 stack pages, 165 table pages, 17 sampled response pages and 175 unresolved pages. All 76,524 are configured RAM backing in type 5. |
| 3. Bootloader lifetime understanding | **Partial.** Initial/public response, active root and major span owners established. Need complete last-use proof for staged ELF, both entry stacks, loader objects and gated/runtime references. |
| 4. PMM coverage correctness | **Pass in measured domain** through 8 GiB, with no unexplained managed, free or class counts, no usable alignment losses and high-RAM admission. Absolute 16 GiB ceiling remains. |
| 5. Physical memory optimization feasibility | **Candidates exist; zero confirmed recovered bytes.** Strongest separate candidate is the staged ELF. Existing packaging savings and current live boot structures are not an additional reclaim budget. |
| 6. Future boot reclamation design readiness | **Ready for targeted lifetime design/evidence; hold implementation.** Need a complete physical range allowlist, ownership/copy contract, AP/exception fences, firmware and root reachability, allocator admission and error/rollback proofs for each supported boot path. |
| 7. Independent Display heap optimization readiness | **Ready for a scoped opt-in service investigation** under MEMORY-03 geometry, workload, latency and lifecycle gates. No kernel change, default activation or savings claim follows. |

Reproduce the ledger with `python3 target/memory-04b/reconcile.py`. The evidence includes QEMU maps, serial and displays, raw allocator data and telemetry, GDB entry captures, physical hashes, firmware-only outputs, input manifests and the failed initial observer attempts. S5 requires the explicit guest receipts; host QMP quit is not a shutdown pass. Predecessor hashes and the tracked diff are unchanged. No commit or push was made.
