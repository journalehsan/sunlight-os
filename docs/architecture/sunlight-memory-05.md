# SUNLIGHT-MEMORY-05 — boot resource ownership

December 20, 2026. The ordinary boot seed occupies **93,018,292 distinct
payload bytes in each of three backing locations**. At the settled desktop
the locations touch **68,155 different physical frames**. The existing
opt-in compressed module replaced those seed locations with a single
**21,921-frame** archive and saved **180.62 MiB** of counted resident
backing, with either stack profile. This is separate from the measured
**65.87 MiB** stack saving. Eager stacks and embedded resources remain
the defaults. The module is an experiment: production activation is blocked.

See the [machine ledger](sunlight-memory-05-results.json),
[raw runs and inventory](../../target/memory-05/),
[MEMORY-03](sunlight-memory-03.md), [its ledger](sunlight-memory-03-results.json)
and [MEMORY-02B](sunlight-memory-02b.md). The four predecessor ELF/ISO hashes
verify. Their bytes and their results were left intact. Fresh locked release
builds use source `1c95445cb` and workspace version 0.3.10904-alpha.3;
the predecessor images report 0.3.10901-alpha.3. Both give the same seed
volume and read-only page count. The fresh ordinary VFS ELF is slightly
different and has its own hash. No runtime source was changed.

## Source and lifetime

```mermaid
flowchart TD
    sources["Checked-in assets, generated fonts/images/audio, built ELF inputs"]
    seed["sunlight-fs/ramfs.rs: static path/attribute/slice table"]
    catalog["kernel/build.rs: Cargo/native SDK builds + kernel launch catalog"]
    inner["Linked VFS ELF containing the seed"]
    iso["Hybrid ISO: Limine + kernel ELF"]
    staged["Limine staged ELF: bootloader-reclaimable, outside PMM"]
    image["Limine PT_LOAD destination: pinned kernel image"]
    kfs["Kernel compatibility root: borrows standalone seed"]
    vfs["PID 3 PT_LOAD frames: copies from nested VFS ELF"]
    root["Ring 3 VFS root: borrows PID 3 seed"]
    overlay["Tmpfs inode overlay: quota-backed, writable and independent"]
    proc["App ELF PT_LOAD frames or owned decoded asset"]
    archive["Opt-in SUNRES01 module: one pinned archive outside PMM"]
    sources --> seed
    sources --> catalog
    seed --> inner
    seed --> image
    inner --> iso
    catalog --> iso
    iso --> staged --> image
    image --> kfs
    image --> vfs --> root
    root --> overlay
    kfs --> overlay
    root --> proc
    image --> proc
    seed --> archive
    archive -. "kernel HHDM and VFS RO/NX mappings" .-> root
    archive -. "same backing" .-> kfs
```

- **Build.** [The seed](../../sunlight-fs/src/ramfs.rs) is a compiled
  `RamEntry` table of literals, manifests, resource files and
  `include_bytes!` inputs. It contains directories, metadata and content.
  It is distinct from [the kernel build script](../../kernel/build.rs),
  which stages the native ELF catalog, including init, VFS, utilities,
  services, SVG/native-std apps and Yazi. The latter invokes
  [native std](../../tools/build_native_std.sh) and
  [SVG builds](../../tools/build_svg_apps.sh). Examples of asset generation
  ahead of linking include [icon rasterization](../../tools/prerasterize_icons.py),
  [SIMG](../SIMG_V2.md), and the
  [Empires packaging](../../tools/package_empires.py) and
  [WAV finalization](../../tools/empires_wav_finalize.py) tools. These
  source/build representations do not occupy separate guest frames by
  virtue of existing on the host.
- **Packaging and handoff.** [Hybrid ISO construction](../../tools/make_hybrid_iso.sh)
  copies the kernel ELF; ordinary images carry no resource module.
  Limine stages the file and loads a contiguous kernel image. PMM reserves
  the destination plus covered BSS and never admits the current
  bootloader-reclaimable ranges. “Reclaimable” describes the Limine map
  type. The [historical staging capture](../memory/compressed-boot-resource-module.md)
  verified a complete staged ELF after Phase 3 in a different image;
  MEMORY-05 does not add this as a fourth confirmed desktop copy. Separately
  track the early framebuffer/MMIO apertures, PMM owner and bitmap arrays,
  the boot splash and the 16 MiB kernel heap.
- **Root construction.** [Kernel bootstrap](../../kernel/src/main.rs) retains
  the kernel-side seed, loads VFS and then authorizes the original boot PID
  as trusted VFS. [VFS startup](../../services/vfs_server/src/main.rs)
  chooses the seed, filters the private state subtree in the current KV
  configuration, and mounts the same [boot-root implementation](../../services/vfs_server/src/boot_root.rs)
  in both profiles. [Tmpfs](../../sunlight-fs/src/tmpfs.rs) keeps
  borrowed static payloads and allocates its namespace/handle/time state
  separately; an open pins an object or description according to the
  existing path. Kernel and VFS mounts do not share mutable inodes.
  A preserving write materializes the selected inode; truncate can start
  with no copy. Mode, caller policy and inode identity are distinct from
  whether initial bytes are borrowed. Shared content does not share
  permissions or writes.
- **Execution and reads.** [Embedded spawn](../../kernel/src/process/spawn.rs)
  resolves the approved launch catalog and copies `PT_LOAD` ranges into
  a new VM in [the ELF loader](../../kernel/src/process/elf_loader.rs).
  Standalone file execution can instead retain a VFS descriptor and use
  [a VFS snapshot](../../services/vfs_server/src/open/snapshot.rs) and
  [kernel acquisition](../../kernel/src/ipc/vfs_registration/executable.rs).
  Those stages can coexist temporarily and are released after load or
  close. The probe's independent snapshot was 10–11 KiB per launch;
  the MEMORY-03 upper bound for that acquisition is 1,082 pages. The
  application VM's own image survives until exec/exit and its writable or
  zero-filled backing is independent. Assets use ordinary file IPC or
  app-local compiled resources. [Vortex](../../services/sunlight-vortex-shell/src/main.rs)
  reads and decodes the wallpaper and renders into its desktop surface;
  [TTY](../../services/tty_server/src/main.rs) and Vortex also compile the
  login SIMG into their ELFs. MiniType and SVG assets can be linked into
  consumers. [Melody Mina](../../melody-mina/src/main.rs) reads encoded
  media; [output](../../sunlight-media/src/output.rs) submits PCM to
  audiod. Decoded pixel/PCM buffers and mutable app data are separate
  representations, and render targets mapped by more than one process
  are shared PFNs. Do not add either to the exact seed duplicate count.
- **Final ownership.** Kernel image and archive bytes have boot lifetime.
  VFS live image and overlays belong to its address space. A last
  supported close settles unlinked dynamic objects; chunk release follows
  pool occupancy. BootSharedData lets [VM teardown](../../kernel/src/process/address_space.rs)
  drop PTEs without freeing archive frames. The module is mapped only to
  the authenticated original bootstrap VFS path. No demonstrated
  replacement VFS inherits that mapping, runtime mounts or mutable state.

## ELF and RAMFS composition

The stripped VFS ELF was extracted from the actual kernel ELF, identified
by its boot strings and program headers. [The inventory script](../../target/memory-05/inventory.py)
decodes both linked seed tables by their pointers and paths, groups
payloads by SHA-256 and computes unions of file, VA and page intervals.
`readelf -lSW` captures the file sections and load segments. A supplemental
link-map rebuild did not match the booted binary's hash and was excluded
from exact byte attribution.

| Fresh ordinary VFS component | File or logical bytes | Guest backing |
| --- | ---: | ---: |
| Complete nested stripped ELF file | 93,680,280 | Pinned kernel image; includes ELF structure and file padding |
| `.text` | 547,541 | 134 RX pages; 1,323 bytes of page rounding |
| `.rodata` | 93,122,592 | 22,735 exclusively RO pages; 32 bytes use the boundary page also containing writable GOT |
| ↳ Unique seed payload intervals | 93,018,292 | 22,718 touched PFNs, overlapping the containing RO pages |
| ↳ Seed records / additional path bytes | 30,192 / 19,413 | Included in RO, even though serving VFS filters the table |
| ↳ Remaining constants, linker layout and metadata | 54,695 | Included in RO; no exact constants-versus-padding split for the stripped artifact |
| `.got` and `.data` | 24 / 32 | Two RW pages containing file bytes |
| `.bss` plus zero fill | 266,352 BSS bytes | 66 fileless RW pages, including 64 libc arena pages |
| Whole live ELF | — | 22,937 unique frames, no double charge for the boundary |
| Opt-in module build, whole live ELF | — | 216 unique frames: 135 RX, 13 RO, 2 file-backed RW, 66 fileless RW |

The 629 seed entries include **146 directories, 483 files (481 nonempty)
and 294 distinct nonempty payloads**. They name 158,670,043 logical bytes;
65,651,751 logical alias bytes already reuse the same linker ranges.
Owner write bits remain on the seed files: absence of initial private
writable bytes is not a read-only file policy. Table counts describe linked
inventory rather than live directory exposure: ordinary and module roots
apply the same filtering and path traversal. One baseline example is
`/usr/share/sunlightos/fonts/minitype/sunlight_ui_13.mtf`: the file and
immediate parents are in the image, but the seed lacks the `/usr` directory.
Native stat returned ENOENT in both paths; rendering uses linked fonts.

| RAMFS category | Paths | Logical bytes | Linked payload span, one seed |
| --- | ---: | ---: | ---: |
| Audio tracks and samples | 18 | 64,137,702 | 41,284,939 |
| Wallpaper and login | 6 | 20,138,638 | 20,138,638 |
| Other images, including aliased sample pictures | 24 | 63,971,304 | 21,323,768 |
| App executables in the seed (Helios Git and Btop) | 2 | 7,184,720 | 7,184,720 |
| Other executables (DOS bundles) | 8 | 61,505 | 58,327 |
| Fonts and font metadata/licenses | 20 | 946,130 | 946,130 |
| Icons | 16 | 9,477 | 7,627 |
| Documentation | 28 | 483,798 | 361,515 |
| Configuration and app metadata | 36 | 10,701 | 10,701 |
| Directories | 146 | 0 | 0 |
| Other (fixtures, boot/test data and bundle files) | 325 | 1,726,068 | 1,722,064 |

Native apps, native services and ordinary system/boot utilities are in
the **kernel's separate launch catalog**, not three additional VFS seed
categories. No standalone ELF library class was found in the admitted
ordinary table; private app/loader inputs and optional Helios DSO fixtures
have their own profiles. File data at mount requires **zero separate
immutable data frames**. Fragmentation for static entries is linker or
boundary slack, not one page allocation per file. The writable tmpfs
quota (64 MiB and 4,096 inodes per default mount) is a limit, not reserved
physical memory. Each settled VFS has one 512 KiB anonymous data-pool
chunk outside its static arena. Per-inode occupied pages inside that chunk
and the exact metadata split inside kernel/VFS heaps were not visible
to the owner ledger; do not report unused backing as free PMM frames.

Largest linked objects, exact logical bytes. The section is `.rodata` in
both ordinary ELFs, and the pages column is the live VFS interval rounded
at its actual address. Each item is retained and borrowed at init, then
available on demand while the root is live. All rows use `include_bytes!`
of the listed source (Git is a packaged Helios ELF); file read/rasterize,
playback or load makes a separate consumer representation as appropriate.

| Source | Bytes | VFS pages touched | Runtime use |
| --- | ---: | ---: | --- |
| `SunlightEmpires.sunapp/Resources/music/combat.wav` | 5,760,044 | 1,408 | Game playback |
| `SunlightEmpires.sunapp/Resources/music/menu.wav` | 5,760,044 | 1,407 | Game playback |
| `SunlightEmpires.sunapp/Resources/music/peace.wav` | 5,760,044 | 1,407 | Game playback |
| `Git.sunapp/Program/git` | 4,429,976 | 1,083 | Helios executable acquisition |
| `assets/sounds/002-Zamfir-EinsamerHirte.mp3` | 4,201,187 | 1,027 | Two home library names; audio player |
| `docs/images/wallpaper2.simg` | 3,973,253 | 971 | Selectable wallpaper |
| `docs/images/wallpaper4.simg` | 3,618,590 | 884 | Selectable wallpaper |
| `assets/sounds/the-living-sunlight-48k.wav` | 3,456,044 | 845 | Two home library names; audio player |
| `assets/sounds/014-SecretGarden-SongFromASecretGarden.mp3` | 3,444,342 | 842 | Two home library names; audio player |
| `docs/images/Samples/03_blue_garden.simg` | 3,385,188 | 827 | Three names; image viewers |
| `docs/images/wallpaper3.simg` | 3,256,155 | 796 | Selectable wallpaper |
| `docs/images/sunlight-login-background.simg` | 3,055,470 | 747 | Login asset; additional TTY/Vortex link sites |
| `docs/images/wallpaper.simg` | 3,025,315 | 740 | Default Vortex wallpaper |

Every path, hash, offset, file mode, source match, alias and rounded span
is in each ordinary profile's `*.inventory.json`. Runtime asset consumers
may use files long after startup; current first use or idle inactivity is
not a reclamation fence.

## Physical census and measured savings

The QMP diagnostic independently reads the PMM owner array and user page
tables. For ordinary boot it joins every nonempty linked seed span to
the image base or PID 3 translation. Outside the PMM pool, the module's
21,921 live PID 3 PTEs equal the contiguous Limine frame range exactly.
A physical dump of the whole archive matches the host SHA-256. For
ordinary images 16 sampled large-object prefixes match across all three
physical locations. Full payload identity comes from the two linked ELF
tables plus the exact loader copy and live PTE coverage. The 22,736 PTEs
touching the ordinary RO load include the shared RW boundary page.

| Ordinary seed location | Payload bytes | Distinct touched PFNs | Ownership and lifetime |
| --- | ---: | ---: | --- |
| Standalone kernel seed | 93,018,292 | 22,719 | PMM image; boot lifetime |
| VFS ELF embedded in the kernel | 93,018,292 | 22,718 | Different PMM image PFNs; boot lifetime |
| VFS live RO payload | 93,018,292 | 22,718 | PID 3 private frames; VM lifetime |
| **Union** | **279,054,876 across sites** | **68,155** | 279,162,880 B of frames touched |
| **Repeated bytes beyond one payload** | **186,036,584 (177.42 MiB)** | — | Exact content duplication in this domain; touched pages can contain other bytes |
| Opt-in compressed seed | 89,785,609 archive bytes | 21,921 | One physical allocation, kernel and service views; pinned outside PMM |

Aliases within an ELF cause no additional mappings or allocations. The
two image intervals often sit in the same larger kernel image allocation;
they occupy different PFNs. Temporary executable snapshots, bootstrap
staging, runtime decoded buffers and independent mutable inodes are
outside the 186,036,584-byte subtotal. Some assets also occur in other
nested ELFs and active processes; the exact subtotal does not claim a
global count of all equal byte ranges in every resident allocation.

Eight independent 2 GiB desktop boots (two per cell, reversed second
order), PC BIOS KVM with two vCPUs, VirtIO GPU 2D at 1280×800, unchanged
damage-only Display and a fresh snapshot disk pair per run. All eight
report TSC/LAPIC one-shot at boot and end with guest ACPI S5. The timing
baseline is the current four-cell build, not the historical MEMORY-03
clock. CPU pressure and firmware load time vary; diagnostic/workload
guests are separate.

| Profile | Kernel image PFNs | VFS private PFNs | VFS mapped shared PFNs | Raw private / shared PFNs, machine | Dynamic PT PFNs | Settled PMM used | Used + pinned module |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| A eager, ordinary | 77,453 | 23,577 | 1 | 63,971 / 1,004 | 392 | 574.01 MiB | 574.01 MiB |
| B eager, module | 32,015 | 856 | 21,922 | 41,250 / 1,004 | 392 | 307.77 MiB | 393.39 MiB |
| C demand, ordinary | 77,454 | 23,108 | 1 | 47,108 / 1,004 | 392 | 508.14 MiB | 508.14 MiB |
| D demand, module | 32,016 | 387 | 21,922 | 24,387 / 1,004 | 392 | 241.90 MiB | 327.53 MiB |

Raw reconciliation is image + 4,096 kernel heap + page tables + private +
shared + 31 other = managed used, independent of Tasks. The archive never
enters that equation. Each module profile removes 45,438 image and 22,721
live VFS frames and adds 21,921 out-of-pool frames. Net **46,238 frames /
189,390,848 B** saved. The difference between eager and demand is 16,862
frames in both resource profiles. Counting only the difference in PMM used
would overstate the resource saving by 85.63 MiB. Conversely
`configured RAM - free` includes Limine/firmware and pool exclusions and
cannot be labeled resident asset usage.

The current module mistakenly sets a static RAMFS carve from the logical
byte sum even though the seed is no longer in the kernel image. That
clamps the entire image into the RAMFS bucket. Accounting also adds
the module to a managed conservation equation even though PMM excludes
it. Raw PFNs and the module hash reconcile independently with zero frame
delta; the prototype's display/accounting category split is not valid.
The ordinary logical RAMFS carve also overattributes aliases within the
reserved image. Neither should stand in for a physical interval union.

The eager handoff proxy (rounded staged ELF + destination + optional
archive) falls from **593.33 to 323.97 MiB**. This is a fixed-overlap
model, not a timestamped peak; it omits loader work and firmware
allocations. Pilot serial provides PMM low-water checkpoints through
session discovery; ordinary has only sampled comparable peaks. Desktop
and application checkpoints, including pre-test baselines and completed
probe close samples, are in the ledger. The media workload sampled
159,380 ordinary managed frames and 91,221 module managed frames
(113,142 including the archive). After both apps and the Terminal
closed, the paired desktop screenshots match and the samples return
to 146,947 and 78,788 managed frames respectively. The full boot/interactive high
water, short-lived request buffers and a matched all-apps-settled memory
sample were not obtained. No pressure or case-specific feature removal
was used to improve the result.

## Compatibility, latency and boot limits

Independent liblz4 decoding matched **all 629 paths, attributes, sizes
and 158,670,043 logical bytes** against linked bytes and SHA-256 identities.
The packer also ran its independent in-tree readback. Archive components:
34,533 bytes of header/inventory, 275,400 descriptors, and 89,475,676 of
stored blocks, with 5,151 of 22,950 distinct blocks compressed. There is
4 KiB of decoder scratch per read, another 4 KiB scratch on first
preserving write, and no decoded file cache. Raw blocks still incur
checksum validation. Tables live inside each owner's memory.

Three successful native probe invocations per profile enumerated files,
checked permissions metadata and known lengths, and matched independent
full-file and cross-block checksums for motd, Git icon, wallpaper, MP3
and Git ELF. Each used two independent descriptors, sought and reread
with both live, and checked EOF twice. Dynamic write, replacement after
closing the destination, truncate and unlink passed. A seed write to
one Welcome-document inode changed only that inode and restored its
contents without changing the alias. Earlier tests exposed two separate
ordinary/module failures: the missing MiniType traversal parent and
replace-over-an-open-destination invalidating the old description,
followed by the VFS `BadHandle` panic on retirement. The latter is not
a successful cleanup or an optimization regression. Those attempts were
retired; the follow-up uses fresh snapshot disks. Overlapping distinct
processes reading the same resource was not repeated in MEMORY-05;
MEMORY-03 retains that evidence for its external media fixture.

The initial UI pair reached the visible windows and exercised input
for Terminal, Files, Edit, Calculator (twice), Calendar, Reminders,
System Preferences and Tasks Monitor. Screenshots and input receipts are
in the two `*-ui-r2` directories. Exit 143 after an ordinary close request
is recorded separately from a clean application exit. Tasks Monitor
showed interaction but its detach did not settle in that automation.
Independent media runs opened the bundled MP3 through Melody Mina and
recorded consumed PCM frames with zero underruns in the captured interval.
Voice Recorder opened, showed pixel changes after input and closed with
exit zero in both configurations, as did Melody Mina. Terminal's close
reaped with exit 143; the later shutdown automation did not refocus the
Terminal in these media runs. QEMU used the null audio backend; this confirms the guest
audio path and counters, not audible output or physical capture. The
same boot and file checks left storage policy unchanged; the FAT/Edit
and detached media restrictions from MEMORY-02B still stand.

| Median, two boot runs per cell | A | B | C | D |
| --- | ---: | ---: | ---: | ---: |
| Core readiness, host s | 23.36 | 15.15 | 21.22 | 19.89 |
| Wallpaper ready, host s | 24.92 | 16.61 | 22.65 | 21.47 |
| VFS started → Phase 3, host ms | 30 | 30 | 15 | 15 |
| VFS CPU, % of two-vCPU capacity | 0.41 | 0.26 | 0.51 | 0.26 |
| Guest busy, % of capacity | 6.08 | 5.37 | 5.09 | 5.93 |
| Wallpaper sequential reads and checksum, MiB/s | 15.19 | 11.10 | 16.97 | 13.74 |
| MP3 sequential reads and checksum, MiB/s | 13.82 | 11.45 | 16.69 | 12.92 |
| Git ELF sequential reads and checksum, MiB/s | 12.07 | 8.12 | 16.90 | 12.43 |

Boot timings are host observations through serial (about 30 ms polling
resolution); the VFS interval includes initialization and Phase 3 probes,
and cannot isolate decompression. The CPU window is desktop→15 s,
sampled guest counters, with no workload. This preserves sub-1% VFS idle
in this window, without a new wake or IPC policy. Opens, first 4 KiB
reads and cross-block reads have cycle counts in the ledger. For the
wallpaper, mean cycles per read/EOF at the median of each three-invocation
set were 650k → 856k eager and 566k → 700k demand. The stream measurement
includes the native syscall, scheduling, copy and the probe checksum;
it's evidence of repeated read cost, not isolated decompressor CPU.
GUI executable startup and asset rendering include different async work;
per-launch times and raw logs are retained, with no isolated executable
or decoder latency improvement claim. VFS remains event driven.

| Eager reduced RAM | Ordinary | Existing module |
| --- | --- | --- |
| 1 GiB | Desktop / Calculator visible / S5 in idle run; 155.02 MiB free settled | Desktop / Calculator visible / S5 in idle run; 513.56 MiB free settled |
| 768 MiB | Kernel/VFS/TTY; HDA DMA allocation fails, session core gate does not complete | Desktop, Calculator visible; S5 in idle run; 257.44 MiB free settled |
| 512 MiB | Guarded Limine reports contiguous ELF allocation OOM; no kernel entry | Unguarded timeout retained. Guarded boot reaches desktop with 479 free frames (1.87 MiB), 68 compressed backing pages and 180 logical swap pages; Calculator spawn ENOMEM, no ordinary shutdown receipt |

Calculator close exit 143 in the separate low-memory app launches is
preserved. Low-memory boot success is limited to the tested topology.
Module low-water serial checkpoints include swap counters; there was no
configured-RAM guarantee or full desktop pressure run. Historical
[boot-resource](../memory/compressed-boot-resource-module.md) and
[runtime accounting](../memory/compressed-boot-runtime-accounting.md)
experiments used an older feature/image mix and TCG; their 512 MiB
upstream service readiness and later ENOMEM are separate observations.

## Design decision

| Approach | Memory / startup / runtime | Lifetime and compatibility |
| --- | --- | --- |
| A. Borrow immutable RAMFS bytes | **Already implemented**; repeating it in VFS saves zero. No decode or eager payload allocation. | Per-inode write overlays, existing modes, independent mounts. The borrowed source must outlive every inode/open using it. Same restart boundary as today. |
| B. Transfer backing | No net gain if transferring current borrowed slices alone; they share kernel-owned pages. Could save a copy only with independent suitable frames. | Ownership and alias/partial-page handling require tracking pins and rollback; transfer cannot conflate kernel and VFS mutable state. Defer. |
| C. Reclaim bootstrap sections | For startup-only material, potential lower steady memory; peak unchanged unless packaging also changes. Asset and catalog pages are not startup-only. | Need page isolation, proof no late access and a retire owner for failures/restart. The staged ELF could be a distinct later reclamation audit. |
| D. Share executable backing | VFS-only reuse of read-only ELF pages could avoid up to about 88.8 MiB of VFS PT_LOAD backing before layout/page-table costs. No repeated decode. | Existing pinned RO module works for resource bytes; ordinary kernel ELF bytes have no page-isolated, verified native executable sharing contract. Code RO and writable/BSS edges must be handled separately. |
| E. External raw bundle | Projected first-order saving about 177 MiB if one raw seed plus tables replaces three copies. Removes nested staging weight without per-block decode. No raw candidate measured. | Keep diskless boot and the existing VFS endpoint; a lifetime owner must register and pin the bundle through restart, and seeded writable inodes remain private. |
| F. External compressed bundle | Existing opt-in module measured **180.62 MiB** net and ~269 MiB lower handoff proxy; slower repeated file reads. Startup timing and 768 MiB capability are encouraging. | Bounded block scratch and no decoded cache; archive pinned, mappings RO and NX, two independent roots. Accounting, replacement-VFS admission and parity gates remain open. |

The bounded pilot is F using the **existing opt-in configuration**
(`sunlight-kernel/boot_resources` with its paired
`sunlight-vfs-server/boot-resources` build). The ordinary build script
already passes this feature to the paired VFS for the default production
service graph. No new format, manifest, boot behavior, filesystem policy,
general deduplication, loader ownership transfer or default change was
introduced. The difference between A and F is **where the existing
borrowed bytes live**. For a less intrusive production candidate, compare
raw and compressed payloads on the same authenticated admission path
before choosing a decoder policy. Do not release the module or grant a
new VFS instance an unauthenticated mapping.

Regression receipts: both locked release variants and stack controls
built; filesystem 147, IPC 194 and telemetry 13 pass in both host profiles.
VFS 108 pass and the same historical boot-root host test fails in both
(see [IDLE-03](sunlight-idle-03.md)). Standalone SDK: 127 pass, three
secret-store tests excluded after the combined run stalled; combined
feature-unified SDK run had nine allocator/dirent failures. UI/media
standalone suites passed (38 and 279 tests in the combined UI/media-only
invocation); Melody Mina's 27 host tests passed. No full workspace
or physical hardware qualification is claimed.

## Readiness

1. **Exact duplicate volume:** 186,036,584 repeated bytes in the three
   proved seed locations. Additional nested assets, staged image and
   transient decode are separate, not added as removable bytes.
2. **VFS read-only attribution:** closed for load-page count and seed
   bytes. 54,695 ordinary RO bytes remain grouped as non-seed constants,
   metadata and linker slack.
3. **RAMFS correctness:** borrowed seed and independent overlay/read
   semantics corroborated. Full mutation parity remains open because the
   ordinary and module paths both fail live destination replacement.
4. **Experimental readiness:** reproducible as-is for isolated tests.
   Failed lifecycle/close attempts, raw-versus-compressed cost, correction
   of accounting and replacement VFS lifetime block a qualified pilot.
5. **Production:** blocked. Keep eager main stacks and ordinary backing.
6. **MEMORY-05A:** ready for design/qualification. Separate pinned
   out-of-pool PFNs from managed totals and publish physical rather than
   logical file bytes. Use the existing bootstrap trust boundary to
   design restart admission, quiescence and explicit mutable-state
   ownership. Compare a raw archive with the current module on the same
   topology. Require independent removal-safe page and latency proofs.
7. **MEMORY-06:** targeted VFS diagnostics only. Cache, descriptor,
   restart or IPC policy changes have no basis in this milestone.

The source-tree deliverables are this document and the machine ledger.
Raw evidence includes both failures and successful attempts;
no commit or push.
