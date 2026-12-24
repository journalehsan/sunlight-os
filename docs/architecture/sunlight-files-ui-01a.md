# SUNLIGHT-FILES-UI-01A

**Qualification: PARTIAL.** Five matched release pairs confirmed a launch
regression in SUNLIGHT-FILES-UI-01. They did not establish a settled CPU
regression. The repairs address observed startup work and stale mount
completion. The [results manifest](sunlight-files-ui-01a-results.json)
separates the historical releases from the repair builds. The
[original qualification](sunlight-files-ui-01.md) remains intact.

## Startup and storage repairs

In five new matched boots, first visible Files took a median 150 ms
before the sidebar change and 240 ms with the sidebar. Process creation
was 40 ms in each run. Window registration to first draw took 20–30 ms
before and 110–130 ms after the sidebar change.

Files now submits its initial frame before starting inventory discovery
in the existing ready callback. Preferences and an explicit launch path
are applied first. Drives and mounted cards populate when that scan
returns and the sidebar retains its effective width. The callback runs
on the UI thread: first visible and event-loop admission are distinct.
In the first repair, the instrumented sidebar startup stage consumed
90–100 ms, while the deferred storage scan consumed 0–20 ms in the five
matched startup boots. The final repair batches optional Places checks
through the paged VFS directory reader. Unreadable or oversized listings
fall back to path checks. Matching non-directory or case-variant entries
also use the path lookup. Activation still resolves the actual VFS path.
In five additional matched pairs against the original sidebar ISO,
the final repair reduced first visible latency from a median 230 ms
(180–250 ms, SD 32 ms) to 150 ms (90–150 ms, SD 33 ms). The Places stage
fell below the guest's 10 ms clock resolution in all five launches.
For the repaired build, the manifest gives phase measurements through
event-loop admission. Native launched-directory and sidebar input checks
are separate from that proxy.

A duplicate focus notification no longer repeats initial refresh.
Reconciliation on a real focus transition uses cached capacity for the
same attachment until its deadline. Explicit refresh and operation
settlement can check metadata immediately. The four-second inventory
and 30-second metadata deadlines still cover external changes.

A mount used to compare its original and current path when deciding
whether to navigate. Going from Home to another directory and back to
Home could make an old request win. Files now compares a navigation
generation captured on request. The hosted regression covers returning
to the same location before completion. VFS authority, mount targets
and shutdown deadlines are unchanged.

## Settled CPU and memory

The two historical ISO hashes match the original results. The five
pairs used offline SeaBIOS Q35 guests, two KVM vCPUs, 2 GiB RAM,
1280×720, identical disposable FAT fixture contents, eight seconds of
settling and at least 60 seconds of sampling per state. Pair order
alternated A/B and B/A. Each pair shared a CPU set; different pairs ran
concurrently on disjoint physical core sets. Host work and shared
hardware still contribute noise. Values are percentages of one host
core, measured over the whole QEMU process; SD is sample standard deviation.
Raw receipts are under `target/files-ui-01a/matched-{1..5}`. The
measurement driver is `tools/test_sunlight_files_ui_01a.py`; the
reboot, lifecycle, overlap and scanout driver is
`tools/qualify_sunlight_files_ui_01a.py`. Preserve the ISO hashes,
CPU affinity, configuration and per-guest serial log when comparing runs.

| State | Pairs | Baseline median [range], SD | Sidebar median [range], SD |
| --- | ---: | ---: | ---: |
| Desktop before Files | 5 | 7.82 [6.32–9.97], 1.32 | 7.67 [6.15–9.95], 1.65 |
| Files visible, mounted inventory | 5 | 12.27 [7.38–15.62], 3.39 | 9.98 [7.57–15.42], 2.98 |
| Image directory with selection | 5 | 11.78 [8.12–14.42], 2.51 | 10.43 [8.33–13.78], 2.02 |
| Closed after four launches | 5 | 9.27 [7.30–10.47], 1.19 | 9.48 [7.23–10.43], 1.29 |

The visible paired changes ranged from −5.63 to +5.22 percentage points.
The previous four-second sample and the new host measurements do not
establish a sustained CPU regression. A separate one-pair telemetry
sample distinguishes scheduler runtime for Files, its thumbnail worker
(zero charged runtime in that sample), Display, VFS and KV; it also
records per-core timer ticks and context switches. Mixed mounted/unmounted
and sidebar-hidden states have descriptive 60-second samples. An
instrumented final release run also captured hidden and collapsed Drives:
QEMU used 15.40% and 22.42% of one host core respectively; Files itself
used 0.238% and 0.179% of one guest core. These are individual
observations. The prior sidebar has no matching collapse or hide controls.
One matched 60-second minimized pair compared the pre-sidebar ISO to
the final repair: QEMU used 22.52% and 23.28% of one host core; Files
used 0.173% and 0.185% of one guest core. Both were restored from the dock
and shut down through S5. This pair is descriptive.

PMM reconciliation measured 320.984/320.992 MiB on the desktop,
344.762/344.773 MiB with Files open, and 21.406/21.410 MiB of Files-owned
private physical pages, identical within each build across all five
pairs. Telemetry separately reports present virtual mappings, including
aliases. A per-application commitment ledger and allocator churn were
not measured.

The source audit found no idle KV reads or unconditional repaint.
Layout is cached after invalidation, rows rebuild on model changes,
and hover setters compare the last value. The event loop blocks on
the existing 200 ms Display wait. Files checks child exit nonblocking
only while it has a pending job. Grid ticks revisit visible entries, but
requests are filtered by the bounded cache and in-flight slot. Preview
invalidation follows selection, navigation or explicit directory refresh.
Per-task wakeups, per-service IPC/metadata counts and paint frequency
were not measured across the five pairs. Retaining bounded storage
observations covers external changes.

## Native qualification

- The durable-state variant used the existing trust option and a
  disposable SUNSTATE FAT image. Both repairs passed divider change,
  group collapse, sidebar hide, same-session reopen, cold restore at
  1280×720 and again at 800×600, and recovery from a malformed four-byte
  value written through native KV. Each accepted boot ended with S5
  and a read-only FAT check. The normal ISO used session storage.
  Hosted tests also cover invalid fields and width bounds.
- The normal native storage lifecycle passed mount and navigation after
  authoritative confirmation, busy withdrawal refusal, unmount after the
  last handle closed, and fallback to Home. Invalid FAT mount failure
  recovered in the UI; that attempt separately refused desktop
  shutdown. A read-throttled run observed repeated activation with
  one outstanding `storagectl` child. The VFS transport then panicked
  and fenced the medium before navigation or completion could be
  verified. The same throttle reproduced the panic on the original
  sidebar ISO; both fixtures were retired. Settlement under overlap
  remains unqualified. Cross-window,
  different-volume, pending close and active shutdown overlap remain open.
- Native maximum-length, empty and mixed-case FAT fixtures booted and
  shut down. This metadata path supports printable ASCII and skips the
  standard no-label sentinel. The reserved boot and state attachments
  have role names. Files keys actions by source or mount incarnation.
  Native duplicate visible labels, identical-capacity action isolation
  and long-label tooltip/hit-target coverage remain open.
- Genuine scanouts cover 800×600 and 2560×1440. With 3840×2160 requested,
  VirtIO backing attachment failed and Display fell back to 1024×768.
  Display currently reports 100% scaling; 125%, 150% and 200% are
  unavailable. KVM at 512 MiB, OVMF at 1 GiB and TCG at 2 GiB each
  passed scanout, orderly close and S5 in separate guests.
- The first repair completed 30 native Files cycles. Cycles 1, 10, 20
  and 30 exercised keyboard navigation, mounted storage, the image
  grid and preview. Each cycle waited for detach, clean exit, reap,
  cleanup and Display removal. There were 38 live tasks before and
  after. Tracked memory rose from 320.957 to 321.070 MiB (29 pages);
  the surviving task telemetry showed 118,784 additional mapped bytes
  in KV and no change in its private bytes. This does not establish a
  memory plateau or prove why the mappings grew. S5 reconciled
  both storage parents and reported zero VFS descriptions and
  references. Live aggregate IPC and VFS reference counts were not
  sampled across the cycle sequence.
- Files copy/paste and Files-to-Vertex paste matched fixture bytes
  through native cmp. The Files-only driver failed a later keyboard
  navigation check, after the byte comparison. The Vertex run also
  passed the light theme and S5. Reverse clipboard transfer was not run.

Selected native captures: [800×600](../../target/files-ui-01a/narrow-kvm/scanout/files-native.png),
[2560×1440](../../target/files-ui-01a/qhd-retry/scanout/files-native.png),
[busy unmount](../../target/files-ui-01a/final-storage/files-busy-unmount.png),
[cycle 30 preview](../../target/files-ui-01a/lifecycle-retry/cycles/cycle-30-preview.png),
and [cold preference restore at 800×600](../../target/files-ui-01a/final-reboot/boot-3/cold-groups-and-width.png).
The [collapsed Drives idle sample](../../target/files-ui-01a/collapse-60/02-candidate/drives-collapsed.png)
also has a native capture.

## Hosted triage

Files: 32 passed and one screenshot writer ignored. With the native
dynamic allocator configured, the hosted libc suite passed 124 and failed
the same nine tests on both source revisions. The allocator calls the
native mmap wrapper, which returns unsupported on the host; subsequent
poisoned test-lock failures are cascades. The same candidate with the
hosted static heap passed 133. Default hosted VFS passed 110 and failed
the same boot-root test before and after. Its MKDIR request lacks the
feature-gated handler in this configuration and the fixture unwraps the
missing reply. With the handler enabled, the targeted test reached a
later assertion and got 0 instead of 2 on both revisions. The second
failure is pre-existing; its cause remains open. No failing assertions
or coverage were removed.

## Readiness

**SUNLIGHT-FILES-OPS-01: ready to begin bounded implementation.** Sidebar
qualification does not block the progress dialog or shared transfer job.
Before enabling asynchronous cancellation, define and test output
ownership and publication: cancel may clean up only the job's own
incomplete destination, publication must preserve no-replace semantics,
outstanding VFS work must settle before close, and the cut clipboard
must consume only committed moves. The synchronous transfer API does
not supply that contract. See [file operations](sunlight-file-operations.md).
No transfer work was implemented.

Recent, remote browsing and physical eject remain platform dependencies
and do not gate the implemented sidebar.
