# SUNLIGHT-ALPHA-INTEGRATION-01 — Alpha release integration

**Implemented; qualification partial.** The release entry point is
`./tools/build.sh --release`. See [rollback](sunlight-alpha-rollback.md)
and [machine results](sunlight-alpha-integration-01-results.json).
No change to debug packaging, timer or scheduler policy, kernel heap,
staged boot storage, authentication, compositor defaults or preferences.

Source de4c3c91f2ea2bdbf3267c8e46fae93a4e31fc48 plus this working tree,
0.3.10921-alpha.3. Prior KBUILD d664689f284be6906ef1065788212d6653880e46;
Alpha KBUILD d115b5569d1eba7594353e19ccae35631d78db94.
Final G.iso SHA-256 e75398c30c8b5bcfc2e16290f2b0696be47cce426e78952e44e7a01fda7a1f4e.
The image is in target/alpha-integration-01/ with release logs, scripts,
per-boot serial logs and reports, and native screenshots under screenshots/.
The older target/sunlightos.iso is not this release.

## Selection and evidence

| Release component | Previous / compatibility | Alpha decision |
| --- | --- | --- |
| VFS resources | Embedded | SUNRES01, one retained archive, existing read-only mapping and VFS generation. No new resource access or extra namespace. |
| Native main stack | Eager | demand_main_stack; same 2 MiB aperture, guards, permissions and argument construction. No worker, Helios or kernel stack switch. |
| Display | Fixed 8 MiB | MEMORY-03B contiguous arena with 256 KiB retained prefix, full 8 MiB bootstrap requirement. |
| top | Legacy | Ratatui native ELF at the existing executable slot. Tasks Monitor remains a separate GUI. |
| Graphical Terminal | MiniType | Fira Code 14 px and supplementary Symbols on successful load; retain MiniType on failure. |
| Listings | Semantic color auto, ls icons off, tree auto | Retain color policy and enable ls auto through existing terminal/profile checks. |
| Shell | Classic | Sunrise for graphical interactive PTYs only; explicit modern sysfetch retained, no auto-fetch. |

The release builder selects independent features and packages the same
resource set using the existing packer. It retains the kernel default VFS
feature chain. No module is passed to an embedded image. Release builds
share staging paths; each build copies its own inputs before packaging.
The prior release used cargo build --offline --release -p sunlight-kernel
and tools/make_hybrid_iso.sh. A separate unstripped baseline build differed
after stripping; its PMM addresses were cross-checked by owner totals and
the compatibility replay, not assumed byte-identical. B–H retain symbols
from the same link as the stripped image.

## Physical measurements

PC BIOS KVM2, 2048 MiB, 1280×800 VirtIO 2D, Intel HDA null backend,
no NIC, snapshot BOOT and MEDIA masters. Login, Vortex, wallpaper,
four seconds settling, Terminal, ls, Alt+F4, reap, second Terminal and
shutdown. Each primary arm reached S5 three times.

| Arm | Selection | Settled frames | MiB |
| --- | --- | ---: | ---: |
| A | Previous | 147031 | 574.34 |
| B | Module alone | 100796 | 393.73 |
| C | Demand alone | 130168 | 508.47 |
| D | Display alone | 145044 | 566.58 |
| E | All memory | 81946 | 320.10 |
| F | Modern Terminal only | 147240 | 575.16 |
| G | Memory and modern Terminal | 82155 | 320.92 |
| H | Rebuilt compatibility | 147031 | 574.34 |

**Measured A–G: 64,876 frames / 253.42 MiB.** Both engineering goals
were met. The independent arms are not summed. At each paused sample,
count non-free FRAME_OWNER entries by class, require their sum to equal
TOTAL_FRAMES minus FREE_FRAMES, and add the Limine module once after
checking its PFNs are absent from the owner ledger. Tracked is not total
machine occupancy. Outside includes the pin, loader storage and holes.

| 4 KiB frames | A1 | G1 |
| --- | ---: | ---: |
| Managed | 448692 | 472078 |
| Free | 301661 | 411843 |
| Configured minus managed | 75596 | 52210 |
| Pinned subset of outside | 0 | 21920 |
| Kernel image including embedded content | 77536 | 32310 |
| Kernel heap backing | 4096 | 4096 |
| Page tables | 392 | 389 |
| User private, including service stacks and heaps | 63972 | 22405 |
| Shared | 1004 | 1004 |
| Other | 31 | 31 |
| Terminal open, tracked | 153321 | 87640 |
| After close, tracked | 147031 | 82157 |

RAMFS class 9 has no separately tagged frames here; VFS private memory
and embedded bytes must not be counted again. This is not a zero RAMFS
footprint claim. See raw private maps by owner in report.json. Stack
aperture PTE sampling found 17,408 eager versus 544 demand private pages
(Acensus/Ccensus). Display is a subset too: Hcensus fixed 2,048 pages,
Ecensus adaptive 64. Scheduler creation numbers were not reliable owner
PIDs; invalid early observer rows are retained and excluded. No inference
of leak freedom from one recovery sample.

## Timing and inherited limitations

A/G median host start to Vortex 31.13/52.62 s; first Terminal guest launch
receipt 130/340 ms. Three-second desktop QEMU CPU 13.0/26.0 percent of
one host core. Multiple guests and compiles overlapped, particularly in G;
these are observations, not isolation of a feature slowdown. Idle CPU
is not a count of PTY polls. The IDLE-04C foreground path was not edited.

The MEMORY-02/02A/02B sparse growth, guard, zero-fill, failure and exec
coverage is historical. Rapid FAT acquisition and document persistence
limits remain. MEMORY-03A's split extents are excluded; 03B's contiguous
allocator passed 10 hosted allocator tests including first-fit and realloc.
Growth can still cost more. MEMORY-04 through 04C established why staged
ELFs and kernel heap policy stay unchanged. MEMORY-05 through 05C did
not establish performance parity. In 05C the third pair's 64/256 KiB
read P99 increased 25.1/43.8%; four same-file readers delivered 66.0
versus 52.8 MiB/s, mixed sequential/random 79.9 versus 63.2 MiB/s.
These are historical, not new G measurements.

TOP-01/02/03, TUI-01, TERMINAL-FONT-01, TERMINAL-ICON-01,
UTILS-UX-01B/01C/03 and SUNSHELL-UX-01 remain the scope of prior
renderer, glyph, option and fallback evidence. 61 shell, telemetry and
TUI hosted tests passed here. No new equivalence claim for all Top and
Tasks publications, arbitrary glyphs, physical input or text-console modes.

## Native outcomes and open checks

G1–3 reached login, graphical desktop, Terminal, cleanup and ACPI S5.
Recovery deltas were +2/0/0 frames. Gcensus2 independently matched
Display executable text and observed 64 Display and 544 stack pages.
KVM1, KVM4, Q35 OVMF, 1024 and 512 MiB, and TCG completed the same
smoke and S5. P1 used the same kernel and archive repackaged with
clockevent=periodic; the compatibility override was logged. The H rollback
reached S5. The individual memory switches were exercised in isolation;
each visual rollback permutation was not separately booted.

Gextraapps recorded visible frames and process reaping for Calculator,
Tasks Monitor, Files, Edit (Ctrl+O opened Sunlight Dialog), Calendar,
Reminders, System Preferences, Light Lens, Melody Mina, Voice Recorder,
Calculator again and another Terminal alongside the primary Terminal.
Sampled high 94,999 frames (371.09 MiB), recovery +7 frames. This is
a sampled maximum, not an instantaneous peak. Gextrawindows sent drag,
resize and minimize/restore input but captures show focus changes without
the intended complete geometry sequence. Browser coverage remains open.
Gextraprobeclean verified three 1.5 MiB zero/read/write stack traversals,
three ordinary exec replacements and echo reaps, plus Helios linux-echo.
Gextraprobe's FAT fixture containing café.txt failed optional mount with
errno -5; the clean fixture omits that file. Unicode remains unresolved;
no causal attribution to the filename. No confirmed corruption, new kernel
exception or application crash in these observations. Authorization and
ownership invariants rely in part on unchanged mechanisms and prior tests.

Fextra2 and Gextra2 supersede uppercase QMP key encoding failures. Native
captures include both prompt selections, sysfetch and privacy, ls, tree,
cat, pipe, redirection, Top and restored foreground. G Top produced 14
draws, 14 waits, one read, zero timed allocations and a reap. Ctrl+C/D,
editing and completion were driven, not individually asserted. Five-minute
Terminal prompt CPU A/G was 23.19/32.13% of one host core under varying
host load. No relay change; a fresh per-thread no-poll proof remains open.

Gextramedia drove WAV, Ogg and MP3 with Terminal activity. The overlapping
sequence did not establish all three decoders independently. Two playback
streams logged zero underruns; the separate MP3 run logged five zero-underrun
samples. Null HDA is not audible proof. Gextramediasinglevideo and
Gextramediawide measured native timed playback; both returned to baseline.
The wide run included Terminal activity. Per-frame accumulated I/O and
copy-complete to commit-return TSC intervals, converted with guest calibration:

| Source | Submitted rows | I/O median / P99 ms | Commit median / P99 ms |
| --- | ---: | ---: | ---: |
| 320×240 24 FPS | 109 | 3.46 / 8.41 | 0.15 / 1.48 |
| 640×360 30 FPS | 93 | 57.05 / 454.46 | 3.99 / 98.60 |

These include scheduling and are neither isolated server latency nor
scanout. The wide tail exceeds the frame budget. No sustained target FPS
or full-stream completion claim. See the ledger for per-run errors; S5
alone does not qualify an application's workload.

