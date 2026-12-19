# SUNLIGHT-MEMORY-02A — production qualification, 19 December 2026

**02A and overall 02: partial. Production readiness blocked. Default activation: no.**
MEMORY-03 has a measurement inventory only; progression is blocked.
Keep the ordinary release eager (omit demand_main_stack); opt in with
`--features demand_main_stack`. Both retain 2 MiB of virtual space.
No activated release exists. No change to worker, kernel or Helios stacks.

[Results](sunlight-memory-02a-results.json) include per-generation records,
snapshots, run errors and hashes. Evidence: `target/memory-02a/`.
Matched ordinary ELF and ISO hashes were verified against [02](sunlight-memory-02.md).
Desktop runs reused its PC BIOS KVM2 2 GiB 1280×800 VirtIO 2D configuration,
damage-only composition, VFS and scheduler/timer defaults. Fresh disposable
disks per guest. The release pair edit-eager/demand independently observed
146,947/130,085 used pages at wallpaper +3 s, matching the prior six boots'
settled 574.01/508.14 MiB (65.87 MiB saved). Stack attribution is diagnostic:
68 to 2.13 MiB; fresh inventory 545 pages across 34 leaders, sunlightd 154
pages (616 KiB). No ordinary per-stack instrumentation.

## Acceptance and lifecycle

| Gate | Evidence and boundary |
|---|---|
| Seed, argv, env, sparse and deep growth | Prior Ring 3 b/s/d, 4/5/512 stack pages, startup layout and random data; kernel 17 KiB startup test distinct from syscall limits |
| Bounds, NX, allocation failure | Prior ledger and unpublished VM injection, rollback budgets 0–7 and growth OOM pass. Live negative faults, forced OOM and concurrent same-leaf faults unverified |
| Exit | Prior 102 successful cycles, 17,714 stack and 816 table frames reclaimed |
| Exec | 100 audited retirements pass; ordinary reliability unresolved |
| Desktop and recovery | Sequential recovery passes; file persistence, geometry and simultaneous closure incomplete |
| Performance | Read pair passes descriptively; independent controls incomplete |
| Media | Five demand playback and reaping witnesses; no comparative timing claim |

### Exec

chain.S uses native syscall 31. First a missing file returned failure and
the original program checked its deep sentinel before proceeding. Two
distinct static ELFs alternate ordinary argc/envc 2/1 and 10/8 with eight
240-byte argument strings and eight 240-byte environment entries. Deep
checks the last payload bytes and terminator and writes 128 spaced pages;
sparse touches 1 MiB below RSP. Four seed pages throughout. The initial
chain-* runs stopped at authenticated source acquisition after 4 eager,
1 demand and 10 diagnostic successes. retry-* allows up to 16 attempts per
handoff. These refusals are real and excluded from success counts.

retry-audit PID 43 incarnation 95 links generations 100–200 by old/new
generation and physical root. The temporary diagnostic.patch in the evidence
directory records commit, address-space teardown, PMM owner and remaining
charge under existing locks; removed after building audit.iso. report.py
checks links, seeds, final native result and reap. Each retired VM had 5 or
129 stack leaves plus four ELF leaves. 6,700 stack, 400 ELF and 800 table
frames retired before final exit. No retained freed leaves or swap; dead
roots and eight PID-owned frames after each replacement agree with four
new image and four seed pages. Tables are graph counts, not PID charges.
No external shared workload in these ELFs. Final sparse exit code zero:
five stack, four ELF, eight tables, zero remaining PID frames, swap and
cleared IPC entries. This does not inventory every capability or descriptor.

The audit needed 47 additional acquisition refusals beyond the intentional
miss. Ordinary eager completed 100 with 61 additional refusals; ordinary
demand stopped after 21 with code 99 and reaped 133 leaves and eight
tables. Both modes exhibit this failure before replacement. Neither its
cause nor timing sensitivity is isolated. No VFS changes or clean
100-cycle ordinary demand pass claimed.

## Desktop and recovery

ui-* witnessed Files, Edit, two dialogs, Calculator, Calendar, Tasks Monitor,
Preferences and Voice Recorder. See ui-{eager,demand}/tasks67.png and
inventory/tasks.png (native private/shared columns). Multiple windows
remained. The second Tasks activation focused the existing window rather
than emitting the awaited new visibility event; no S5 for these attempts.
Peak sampled eager/demand 170,652/150,343 pages persisted at attempted
recovery. Navigation and picker screenshots are retained; move, resize,
minimize/restore and complete concurrent recovery remain unverified.

files-* failed on a host key escape. Corrected edit-* used Terminal to
launch Edit twice, Reminders, Calculator twice and Files twice. All seven
closed and reaped per mode; both guests completed the read probe and S5.
saved.png shows modified text and a write error; app1.png reopened the
original NOTE.TXT in both modes. No successful save round trip.
Terminal baseline, all seven post-close samples and recovery equal
153,197/135,334 pages with 424 tables in each mode. Sampled peaks were
159,767/141,411 with 450 tables. No accumulating residual in this sequence.
Terminal remained open; this is not a sustained concurrent desktop result.

## Timing and playback

edit-* TSC/one-shot: host wallpaper readiness 16.686/16.929 seconds.
512 cached FAT 4 KiB reads each, median/P95/max ms 1.403/2.492/6.206
eager and 1.137/1.724/3.259 demand. Previous independent pair in carry.
No observed read regression. Prior three boots per mode had mixed clocks,
median busy 6.80/6.69%; concurrent guests and timer admission preclude
attribution. Missing isolated initialization, spawn, interaction, fault
versus steady state, exit, exec, frame/table latency, diagnostic overhead,
synchronous IPC, absolute sleep/receive and window submission distributions.
No clean performance clearance.

audio initially waited for an absent test tone. audio-ready used audiod
readiness and ordinary Melody Mina: WAV/Ogg Vorbis/MP3 progressed to
5824/1813/5830 ms in sampled reports, zero reported underruns, three EOFs,
leader PIDs 43/45/47 each reaped 4,920 leaves and 19 tables. video-main
and video-wide used the existing MEDIA-04B A.elf probe, 320×240 and
640×360 MJPEG AVI EOF 120/150 frames, cleanup and 2,105 leaves/13 tables
each. Media harnesses are separate from VirtIO desktop timing. No physical
audio, full system recovery or stack-specific disturbance inference.

## Compatibility and next inventory

Prior demand KVM1/KVM4/Q35 OVMF KVM2/TCG2 and 1 GiB BIOS reached
Terminal and guest S5. Free pages at desktop +3 s respectively 318948,
318197, 317108, 318687 and 56565. 2 GiB settled free 318689. 768 MiB
reached core/login with 2084 free pages, TIGHTEN and no wallpaper;
512 MiB lacked confirmed core/login and usable free sample. Neither
established launch or S5. No active swap proof; sampled ZRAM zero.
No feature reductions or compressed-boot substitutions.

Fresh inventory: 160 s owner walk joined to 180 s telemetry by PID.
Pages ranked by the larger of telemetry private and observed owned
stack+ELF+brk+anonymous. Vortex and dialog shared address spaces show
zero private in Tasks; do not add their mapped totals again.

| Consumer | Owned estimate | Main | ELF incl. BSS | Anonymous |
|---|---:|---:|---:|---:|
| vfs_server | 23108 | 43 | 16384 | 0 |
| sunlight-vortex-shell | 7070 | 36 | 1422 | 5612 |
| sunlight-dialogd | 5101 | 5 | 484 | 4612 |
| tty_server | 3430 | 17 | 813 | 2600 |
| sunlight-display | 3311 | 6 | 257 | 3048 |
| wayland | 2081 | 11 | 22 | 2048 |
| uac_service | 560 | 17 | 543 | 0 |
| sunlight-tls | 366 | 4 | 298 | 64 |
| net_server | 316 | 4 | 312 | 0 |
| audiod | 222 | 27 | 170 | 0 |
| sunlightd | 206 | 154 | 52 | 0 |
| wiseowl-memorydb | 107 | 4 | 103 | 0 |

VFS walk capped at 16,384 nonstack pages. Measure its 23,065 nonstack
pages first, then Vortex/dialog buffers and TTY/display anonymous backing.
RAMFS 38,738 pages is a separate system class. Worker backing, static/BSS
split, live allocator bytes, retained capacity and cache occupancy are
unresolved; anonymous pages are not live heap estimates.
