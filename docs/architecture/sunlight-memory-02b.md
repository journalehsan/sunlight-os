# SUNLIGHT-MEMORY-02B — native stack qualification

19–20 December 2026 · **Retain eager native main stacks as the production
default.** Opt in with `--features demand_main_stack`; both configurations
retain 2 MiB of virtual capacity. Standalone ordinary exec works in both
configurations. The rapid ordinary FAT exec chain has a separate acquisition
failure on the eager baseline, and the production acceptance matrix remains
incomplete. MEMORY-03 can proceed as diagnostic accounting only.

[Machine results](sunlight-memory-02b-results.json) index the receipts,
sample distributions and artifact hashes. Raw evidence, disposable fixtures,
input logs and reproducer scripts are in `target/memory-02b/`. The ordinary
pair is the retained, hash-checked [02 release pair](sunlight-memory-02.md),
also used in [02A](sunlight-memory-02a.md). The stack feature is the
build difference; the fixture masters were copied independently for every
guest. No production source, timer, scheduler, filesystem, or policy change.

## Retained qualification

Six matched desktop boots and **65.87 MiB** of confirmed physical savings;
sparse and deep stack growth; 102 successful exits; 100 diagnostic exec
replacements reclaiming 6,700 stack leaves and 800 table frames with zero
final owned frames; seven application closures per mode with baseline
recovery; five multimedia cases through EOF and reap. The retained
reclamation and multimedia suites were not rerun. The small native Ring 3
ELF was reused as a single ordinary FAT exec target, and the stop-on-first-
failure chain was reused solely to attribute the ordinary acquisition failure.

## Ordinary exec

The Terminal starts a small native wrapper through ordinary spawn. The
wrapper calls native exec (31) exactly once and exits with the negated
syscall result if it returns. Reap and, where applicable, the application
entry witness distinguish replacement from wrapper startup.

| Boundary | Observation |
|---|---|
| Embedded executable lookup | `/bin/echo ordinary control` uses the supported embedded path; no mutable VFS file open is needed. Both builds installed the image and the app exited zero under the wrapper PID. |
| Mutable executable lookup and open | `/mnt/ABSENT.ELF` reached VFS OPEN_EXECUTABLE and returned ENOENT (2). Source classifies the reply as Protocol; native exec returns −1, wrapper exits 1. No loader. |
| Metadata and backing file read | `/mnt/HR06.ELF` returned a 9,304-byte executable snapshot. VFS resolves and opens the path, obtains metadata, checks execute access, and reads the file into an owned snapshot before returning the token and size. Successful OPEN proves all these stages; existing serial does not separate the physical device completion time from cache hits. |
| Kernel snapshot read | Successful load proves exact-length PREAD chunks all consumed. These read the VFS executable snapshot. They are distinct from the backend read in OPEN. |
| Validation | A 14-byte `/mnt/BAD.ELF` passed source acquisition and returned “not a valid ELF”. Wrapper exit 1. Do not classify this as an acquisition failure. |
| VM and stack | The successful FAT path logs PT_LOAD mappings, argument/environment stack construction, loaded entry/RSP, and `exec: success`. The embedded path does the same without the mutable source. |
| Application entry and termination | FAT entry at 0x401000 emitted the Ring 3 marker and exited zero in both modes. The same PID is reaped by name, with eight page-table frames. See the per-run raw receipts. |

The rapid chain's non-missing failure is the generic “authenticated source
acquisition failed” with **no** source-step error, OPEN errno, snapshot,
PREAD error, ELF validation or new stack setup for the rejected attempt.
In the historical stop-on-first-failure cases both modes refused the first
call after a successful replacement had installed the new VM but before
its “boot root policy installed” receipt. The latter is logged inside
retained-binding installation under the same scheduler serialization.
In source, `sys_exec` stages a new VFS inheritance binding, then enters the
new image. `Acquisition::step` requires admission for the **current VM
generation**, and `caller_receipt` accepts Bound rows only. A Preparing
row does not satisfy it. The trace ordering and source identify the
post-replacement namespace receipt window; ordinary serial does not expose
the individual early guard or the lease row at refusal. At that boundary,
exec returns native −1; the stop-on-first-failure chain exits 99 and
reaps its last installed image. This is before lookup/storage and cannot
come from demand stack fault handling.

Classification **A at the operation boundary**: both modes refuse the
same operation at the same stage, with different reproduction counts.
The historical eager/demand runs completed 4/1 replacements before
the first refusal. A separate bounded retry workload (`*-chain-r2`)
completed 58/100 replacements, recorded 49/53 non-missing acquisition
refusals, and exited 99/0, respectively. Retrying does not qualify each
ordinary replacement. The standalone embedded and FAT
controls qualify normal entry and termination separately. They neither
qualify rapid ordinary replacement nor prove recovery of the missing
receipt on every path. No filesystem dependence was demonstrated; the
failed acquisition has no new storage completion to attribute.

## Document persistence

The Edit helper calls OPEN with `O_WRONLY|O_CREAT|O_TRUNC` before any
write. It has no file or directory sync in that save path and ignores the
close status. The matched native `DOC.ELF` control used the same flags
and directly captured the native return.

| Operation | Eager and demand, same result |
|---|---|
| Edit-style OPEN, existing FAT NOTE.TXT | Raw −9 (native EIO, libc Failed); no writable FD, no write, no sync or close on that save attempt. Read-only reopen returned the original 14 bytes. |
| Edit-style OPEN, missing FAT NEW.TXT | Raw −9; read-only reopen returned NoEntry. New creation did not occur. |
| Edit-style OPEN, tmpfs NOTE.TXT | FD 3; 14-byte write, close and matching reopen passed. File sync Unsupported. After restart, NoEntry. |
| Write-open without create/truncate, existing FAT UPDATE.TXT | FD 3; 14-byte write, file sync, close and matching reopen passed. Fresh boot from the settled disk recovered the changed bytes in both. |
| Native directory sync | Err(Failed) on both FAT and tmpfs. The native handler returns `ERR_EIO` (raw −9) for a valid path before backend dispatch. |

Both reboot verification runs reached S5, and `fsck.fat -n` passed on
the settled FAT images. The independent [persistence audit](sunlight-storage-persistence-02.md)
reproduced the Edit flags refusal on runtime FAT, and traced the source
path to scoped path authorization before backend truncate. The native
translation loses the lower-level error; neither probe captured a
request-specific VFS error receipt. The same audit proved synchronized
in-place updates on its own fixture, without qualifying a durable Edit save.
[IDLE-03C](sunlight-idle-03c.md) also had a protected-state startup failure
under both VFS controls. The delayed FAT write panics with unsettled DMA
and the separate `Io(Failed)` multimedia incident remain open. Follow-ups
belong to storage: scoped persistent paths, native directory sync, an
explicit application save and publication contract, and the delayed
device settlement failures. No permission or persistence semantic changed.

## Desktop interactions

The matched input logs and screenshots are indexed by run in the machine
results. Window close target clicks and release shortcuts are followed by
detach or exit/reap receipts. Exit 143 is preserved as observed; it is a
closure and reap witness without establishing an application exit of zero.

| Ordinary release app | Matched evidence |
|---|---|
| Terminal | Focus and typed commands observed through actual launches, including both ordinary exec controls. Melody's Alt+Tab switched focus back to Terminal. |
| Files | `*-interaction-3` opened `/mnt/M02B` with `NOTE.TXT`. The Up toolbar click navigated to `/mnt` and listed eight entries in both modes, confirmed by `navigate_done` and before/after screenshots. Ctrl+W closed and reaped both. The earlier IPC follow-up's Alt+Up attempt from `/mnt` left the breadcrumb unchanged with `Access unavailable`. |
| Edit | `*-ui-r2` opened a copy of existing `NOTE.TXT` under `/tmp`, typed `stack test `, saved, closed and relaunched. Both `local-reopen.png` frames display `stack test M02A original`; close and cat receipts followed. This verifies a session-local save and reopen under ordinary Edit. |
| Calculator | Both modes changed the display from 0 to 2 by clicking the digit and opened the menu. `calc-digit*.png` and `calc-menu*.png` capture the response. The earlier key-only attempt registered no display change; Ctrl+W closed and reaped the process. |
| Calendar, Reminders, System Preferences | Opened and visibly presented, then window close detached and reaped each in `*-ui-r3` (exit 143). Calendar and Reminders durable data are separate. |
| Tasks Monitor | Opened the desktop census, produced frames, and closed/reaped in `*-ui-r2` and `*-census-r2`. |
| Melody Mina | `*-ui-r3` changed the collection pane, moved from (176,50) to (139,88), and resized from 1040×720 to 942×720. Alt+Tab focused Terminal. Title pixels disappeared on minimize and matched after dock restore. The window closed, relaunched with a new PID and closed again, all exit zero. |
| Voice Recorder | Visible window and close/reap (exit zero) in `*-ui-r3`. Recording and mic availability are outside this stack gate. |

The earlier `*-ui-r2` failure to restore Melody from the dock remains in
the ledger. `*-ui-r3` corrected the input target and observed restoration.
The first two Calculator pointer pairs observed the requested response but
missed the next Terminal spawn receipt. These are partial harness runs;
they did not establish a Files launch failure. The final pair returned
focus to Terminal before launching Files, visited the same disposable
subdirectory and reached S5 in both modes.

## Ordinary performance

Three sequential matched BIOS KVM2 boot comparisons, 2 GiB, VirtIO GPU
2D, 1280×800, TSC and LAPIC one-shot. Same service binaries, storage
master, release profile and timer/scheduler policy. Automatic calibration
can produce different frequency estimates. Core marks the arrival of
the session foundation readiness receipt after TTY readiness; desktop
marks wallpaper completion. Host times include input/observation overhead.
App trace deltas use the existing guest timestamps rounded to 10 ms.

| Measure | Pairs | Eager median / max | Demand median / max |
|---|---:|---:|---:|
| Core readiness, s | 3 | 18.13 / 18.37 | 17.15 / 17.65 |
| Desktop readiness, s | 3 | 19.50 / 19.73 | 18.51 / 19.01 |
| Terminal application entry, ms | 3 | 40 / 40 | 40 / 50 |
| Terminal visible, ms | 3 | 80 / 80 | 80 / 90 |
| Calculator entry to visible, ms | 3 | 10 / 20 | 10 / 20 |
| Input to embedded exec completion/reap, s | 3 | 0.514 / 0.516 | 0.524 / 0.526 |
| Input to FAT exec completion/reap, s | 3 | 1.246 / 1.249 | 1.237 / 1.247 |
| Idle guest CPU busy, % (12 s) | 3 | 8.20 / 8.34 | 7.67 / 7.68 |
| Settled PMM frames | 3 | 146,947 / 146,947 | 130,085 / 130,085 |
| Sampled peak through Calculator | 3 | 153,197 / 153,197 | 135,334 / 135,334 |

See JSON for each pair, minima, spread, standard deviation and paired
deltas. With three boots, P95 would be the observed maximum; no separate
tail estimate is given. Host launch observations around 132 ms are bounded
by the harness key delay and cannot resolve a small difference. The two
demand runs that used Alt+F4 reached Calculator visibility but that input
did not close it and the harness stopped; use the equivalent prefix only
and preserve both failed runs. Corrected Ctrl+W closed and reaped Calculator
and the full third pair reached S5. Sampled peak is a lower bound and
telemetry can lag rapid launch and closure. Keep the completed seven-cycle
02A recovery evidence.

In the separate completed `*-interaction-3` pair, Calculator's first
visible digit change was observed 456/435 ms after the start of the click,
and close-to-reap at 132.2/131.7 ms. These include pointer injection,
capture, or the harness's 130 ms post-key delay and are coarse bounds on observed
response. They do not isolate guest input or teardown latency. The sample
0.8 s after Calculator close still reported 153,197/135,334 used frames,
the same as the active sample. It does not establish settled recovery for
this workload. Files launch-to-visible was 9,305/297 ms, with guest
entry-to-visible 4,280/40 ms, respectively. The eager outlier is retained
as one observation. An earlier matched Files pair on a different fixture
and initial directory had 50/50 ms entry-to-visible and cannot replicate
the outlier. Independent ordinary startup and teardown timing remain
incomplete. None of these observations warrants a production regression
claim or a policy change.

Cached FAT reads in the fully matched third pair, 512 per mode, identical
checksum 2398395845: eager median/P95/max 0.746/1.016/1.332 ms; demand
0.790/1.144/2.044 ms. Other eager samples and previous 02/02A pairs are
kept separate. The direction differs from both prior matched pairs;
there is no established reproducible regression. Do not attribute the
historical loaded scheduler and storage failures to this read comparison.

## Lightweight controls

Each row uses a matched TSC/one-shot pair. Units are µs; reports are
median / nearest-rank P95 / max. The JSON includes standard deviation,
minima and ranges. IPC samples are averages of 512 complete synchronous
round trips per batch using the existing probe and a 10 ms clock quantum
(roughly 19.5 µs per operation of batch resolution). Both client and
server completed and reaped. Nine batches do not provide a useful P95.

| Control | Samples per mode | Eager | Demand |
|---|---:|---:|---:|
| Synchronous IPC round trip, `*-ipc` | 9 batches | 97.7 / — / 97.7 | 117.2 / — / 117.2 |
| Synchronous IPC with deadline, `*-ipc` | 9 batches | 97.7 / — / 117.2 | 117.2 / — / 117.2 |
| Absolute sleep lateness, `*-sleep` | 60 | 97.3 / 368.8 / 621.3 | 77.8 / 337.1 / 516.1 |
| Absolute IPC receive timeout lateness, `*-probe-r2` | 88 | 98.3 / 837.6 / 1,271.1 | 110.1 / 401.0 / 9,345.5 |
| Full window submission, `*-probe-r2` | 322 | 971.4 / 2,452.0 / 14,718.6 | 736.2 / 2,198.0 / 10,178.9 |
| Damage window submission, `*-probe-r2` | 322 | 338.3 / 1,464.2 / 5,607.3 | 381.9 / 1,885.5 / 3,773.3 |
| Full window submission, `*-sleep` | 322 | 1,059.6 / 2,909.2 / 13,495.0 | 1,232.4 / 4,157.6 / 21,643.3 |
| Damage window submission, `*-sleep` | 322 | 350.8 / 1,548.7 / 15,364.7 | 405.3 / 1,373.9 / 9,419.5 |

The 9.35 ms receive outlier is retained. The earlier paired receive
prefixes had 0.403/0.530 ms maxima before both probes stopped without a
completion receipt; this prefix is not a replicate of the completed
measurement. Full submission changes direction between the two pairs.
The IPC median difference is one batch clock quantum and has only one
independent pair. These data identify candidates for repeat measurement;
they do not establish a persistent stack-related regression. No timer,
scheduler or VFS event handling policy changed.

## Physical memory inventory

4 KiB pages; cells show **eager → demand**. At the desktop with only Tasks
Monitor open, the diagnostic `*-census-r2` pair walked present pages at
40 s guest uptime. Each row joins a PID and VM generation to process
telemetry in that boot; the monitor snapshots before and after the walk
cross-check the state. The ordinary `*-ui-r2` pair corroborated the same
baseline and Tasks Monitor private and shared data. See Tasks Monitor:
[ordinary eager](../../target/memory-02b/eager-ui-r2/tasks.png),
[ordinary demand](../../target/memory-02b/demand-ui-r2/tasks.png),
[census eager](../../target/memory-02b/eager-census-r2/tasks.png),
[census demand](../../target/memory-02b/demand-census-r2/tasks.png).

| Native service | Private total | Main stack | Other private | Shared mapped (SHM subset) | ELF segment backing | brk / anonymous |
|---|---:|---:|---:|---:|---:|---:|
| init | 524 → 16 | 512 → 4 | 12 | 0 (0) | 12 | 0 / 0 |
| timer_server | 514 → 6 | 512 → 4 | 2 | 0 (0) | 2 | 0 / 0 |
| sunlightd | 564 → 206 | 512 → 154 | 52 | 0 (0) | 52 | 0 / 0 |
| UAC (`uac_service`) | 1,055 → 560 | 512 → 17 | 543 | 0 (0) | 543 | 0 / 0 |
| wiseowl-memorydb | 615 → 107 | 512 → 4 | 103 | 0 (0) | 103 | 0 / 0 |
| audiod | 707 → 222 | 512 → 27 | 195 | 4 (0) | 170 | 0 / 0 |
| net_server | 824 → 316 | 512 → 4 | 312 | 0 (0) | 312 | 0 / 0 |
| tty_server | 3,925 → 3,430 | 512 → 17 | 3,413 | 1,005 (0) | 813 | 0 / 2,600 |
| vfs_server | 23,577 → 23,108 | 512 → 43 | 23,065 | 1 (0) | ≥16,384 | unobserved beyond walk cap |
| sunlight-display | 3,817 → 3,311 | 512 → 6 | 3,305 | 1,600 (1,600) | 257 | 0 / 3,048 |
| sessiond (`sunlight-sessiond`) | 544 → 54 | 512 → 22 | 32 | 0 (0) | 32 | 0 / 0 |
| Tasks Monitor (`sunlight-tasks`) | 753 → 321 | 512 → 80 | 241 | 605 (600) | 241 | 0 / 0 |

Single values held in both modes. ELF includes resident image and static
data pages counted by the walk. `brk` and anonymous mapping residency are
heap clues; allocator live bytes are unobserved. Shared mapping charges
are per process and can overlap, and the walk's SHM subset has a narrower
definition than total shared mappings. The VFS walk reached its budget;
neither the capped ELF count nor the remaining 23,065 private pages can
be used as an independent VFS cache measurement. MemoryDB was parked
after startup failed to provision its state path.

| Ordinary desktop state / physical class | Eager pages | Demand pages |
|---|---:|---:|
| Settled managed use, no application window | 146,947 | 130,085 |
| Matched Tasks Monitor open | 148,315 | 131,021 |
| Settled private | 50,817 | 34,937 |
| Settled shared | 14,158 | 13,175 |
| Kernel core | 38,715 | 38,716 |
| Kernel heap backing | 4,096 | 4,096 |
| Page tables | 392 | 392 |
| RAMFS data | 38,738 | 38,738 |
| Other | 31 | 31 |

The settled demand floor is **508.14 MiB**. Kernel core, kernel heap and
RAMFS alone account for about 318.55 MiB. VFS other-private backing is
about 90.10 MiB and is already part of private use. TTY and display also
retain material non-stack backing on both modes. Do not add per-process
shared or image totals to the physical system total.

## Production decision and MEMORY-03

| Gate | Disposition |
|---|---|
| Stack implementation | Positive native main stack seed, growth and lifecycle evidence carried forward. Full ordinary replacement qualification remains open. |
| Ordinary exec | Supported standalone embedded and FAT entry and exit pass. Rapid FAT acquisition window remains an independent baseline issue. Retain the requirement for reliable replacement and accounting of retired generations. |
| Document persistence | Save-open failure reproduced on eager. Tmpfs has a session-local file round trip. Synchronized in-place FAT update survives restart; general document save remains unqualified. |
| Desktop | Named applications reached visible frames; matched controls covered editing, input, menu, file navigation, window movement, resize, minimize/restore, switching, closure and relaunch. Full concurrent teardown and settlement coverage remains open. |
| Performance | Matched observations are available for boot, entry, visible frames, end-to-end exec, idle and cached reads. Independent startup and teardown plus reproducible isolation of significant tails remain open. |
| Savings | Reconfirmed against byte-identical fixtures, 16,862 managed frames (65.87 MiB). |
| Diagnostic coverage | 100 audited old-image retirements stand. These do not waive unqualified ordinary replacement. |

Do not activate demand backing by default. Keep the explicit eager
compatibility configuration by omitting the opt-in feature. No final
activated release applies. The retained ordinary eager release booted,
ran the controls and reached S5. MEMORY-03 may independently measure
service heap and allocator retention using controlled eager and demand
profiles with separate ledgers. Start with VFS static/cache attribution,
then RAMFS residency, Vortex/dialog, TTY and display. MemoryDB is parked
at failed startup; inventory it as such. No heap optimization or production
approval follows from this readiness.
