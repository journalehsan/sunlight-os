# SHUTDOWN-LIFECYCLE-01 · Installed Desktop power transitions

[Results](SHUTDOWN-LIFECYCLE-01-results.json) · [Attempts](shutdown-lifecycle-01-evidence/ledger.json) · [Historical refusals](shutdown-lifecycle-01-evidence/historical.json) · [Checksums](shutdown-lifecycle-01-evidence/SHA256SUMS)

## Finding

A missed reply from Display was classified as a refusal by an application. Sessiond collapsed a 250 ms IPC deadline into ERR_INVALID_STATE. Powerd canceled the entire drain on that error even when almost all of the shared five seconds remained. In diagnostic boot 1, powerd began at 35,310 ms, sessiond recorded the deadline at 35,560 and powerd refused at 35,610. Only the next request reached the owner snapshot, which was empty. The first request had no evidence of a blocking document, slow exit or failed filesystem operation.

The corrected [button control](shutdown-lifecycle-01-evidence/button-2.txt) shows the original condition followed by a successful poll within **one** request. [Files and Calendar](shutdown-lifecycle-01-evidence/loaded-1.txt) show the same condition with real owners. Calendar exited, two Display polls missed their deadlines, Files and its worker exited, then the original drain completed. No second application snapshot or second ACPI event was needed. This is a demonstrated failure mechanism and correction. The specific work that delayed Display was not instrumented.

### Historical attribution

The two commits after e6e6e0549 through 53375068d added boot results and documentation only. Checked all 72 raw serial SHA-256 values against the [original ledger](boot-storage-01-evidence/ledger.json), including baseline, controls, diagnostic, workload, restart and separate required-storage runs. Of 67 generation 7 S5 launches, ten earlier component-ready requests (10, 11, 12, 17, 18, 20, 22, 25, 27, 29) and three visible requests needed another button. The two samples have different readiness criteria.

| Visible boot | Vortex done | Button | Drain | Refused | Second button | First Display snapshot |
|---|---:|---:|---:|---:|---:|---|
| 14 | 27100 | 27400 | 27410 | 27730 | 28230 | 28230, empty |
| 16 | 29020 | 29210 | 29220 | 29490 | 29990 | 29990, empty |
| 17 | 29020 | 29230 | 29230 | 29590 | 30090 | 30090, empty |

Guest monotonic milliseconds. The requester was the lab's QMP fixed-button stimulus, received by powerd as host shutdown. The TTY storage commands and shell had exited. The visible Vortex session was still active and its providers had not been withdrawn. No ordinary application launch was recorded. All 13 diverge after session_drain_begin and before application_close. Successful control visible/15 received the button, began the drain and took an empty snapshot at 27290. No initial reference census, application acknowledgement, nested error code or scheduler interval survives for the failed requests. The second delivery obtained a valid snapshot, allowed logout, and reached clean storage settlement and S5. Vortex readiness alone cannot explain this, since all three visible attempts were already past on_ready_done. No evidence requires a stale registry, delayed death notification, session mismatch, duplicate close, legitimate veto or host-only reporting error. A deadline is strongly supported for those three individual events but cannot be proven retrospectively.

### Matched runs and changes

* Generation 7 reproduced 3/5 first-request failures on boots 2–4. Five S5 exits, eight requests. Generation 8 added only bounded failure logging in sessiond (a7b244a2f). Three of five boots failed initially. All four failed polls, including the second request on boot 2, recorded intent 1 and cause deadline. Nine requests, five S5 exits. The archived driver used one explicit recovery button on refusal. A third button was issued manually for diagnostic boot 2. Concurrent compilation varied host load. Small samples are controls, not rate estimates.
* 8351e5e6a preserves a nested timeout as the existing ERR_BUSY and classifies an outer typed timeout as inconclusive too. Only the same session tuple and same begin intent are polled. Display already snapshots once. Malformed replies, authorization errors, stale identity and peer closure remain fatal. Deadline, outstanding owners, semantic refusal and unconfirmed cancellation have separate traces. No timeout increase, scheduling fixture, blanket IPC retry or new wire type. [IPC](../../kernel/src/ipc/mod.rs) drops stale replies by call generation. A deadline alone cannot determine whether work ran.
* A separate confirmed bypass affected reboot. The [old warm control](BOOT-STORAGE-01.md) detached storage manually and then issued a direct reset. Its serial tail goes from the TTY command to the syscall and reset without an application drain or storage dispatch. Vortex used the same path. 21d48de00 routes both clients through powerd, preserving one atomic [request latch](../../kernel/src/arch/x86_64/power_request.rs). Equal guest requests coalesce. A different guest intent gets busy. A previously queued guest intent wins over a simultaneous sampled button. The latch survives kernel re-entry for copied VFS completion. The irreversible supervision shutdown flag previously closed at submission and had no undo on refusal. It now closes at kernel finish, after reversible Desktop work. Existing tests cover conflicting intents and release after refusal. Timezone recovery under simultaneous shutdown was not fault-injected.
* PowerCtl numbers and message layouts are unchanged. **Return semantics changed** for command 1, which now queues and can return. The in-tree raw noreturn caller was replaced. Old external raw binaries assuming no return need review. The non-returning libc compatibility wrapper still yields after submission. A supported interactive request requires a running powerd. No claim for direct command 0, legacy raw callers or a dead coordinator. The kernel logging macro was corrected in 1d274cf37 after an expression-context build error. No failed build was installed.

## Ownership and ordering

The graph follows the installed alpha-minix path. Source names below are repository relative. An arrow requires progress from its destination. It does not imply that the destination exits.

```text
Vortex Start menu (confirm) ─┐
Terminal PTY / TTY → sshl ──┴→ PowerCtl → request latch ← ACPI fixed button
                                  ↑ claim by powerd
powerd → sessiond LIST → DRAIN(session ID, generation, begin/poll)
            → Display → window close → clients → PTY / audio / VFS / IPC
                  ← original owner gone AND no owned window
       → sessiond LOGOUT → revoke → retire session components → GET Stopped
       → PowerCtl finish → close recovery admission → copied SettleShutdown
            → VFS server → attachment owner → filesystem sync / withdraw
                → block lease release → transport and controller idle
            ← authenticated completion → kernel inventory → S5 or reset
```

* [Vortex](../../services/sunlight-vortex-shell/src/main.rs) dispatches StartMenuAction after [click_power](../../services/sunlight-vortex-shell/src/start_menu.rs) confirmation. [sunshell](../../sunshell/src/main.rs) completes the key reply before submitting so it can service the PTY or TTY. Control Panel has no independent machine-off action identified. Profile changes through powerctl are separate. Sleep is unavailable. The fixed button is delivered through [ACPI](../../kernel/src/arch/x86_64/acpi.rs). A QMP system_powerdown is a button stimulus. A QMP reset or process exit alone proves nothing about guest settlement.
* [PowerCtl](../../kernel/src/arch/x86_64/syscall.rs) dispatches syscall 80. The existing take and clear check is UID 0 and process name powerd. Ordinary submission has no additional UAC challenge in this handler. Direct command 0 remains available for early init and does not attest Desktop drain. No new caller authority or general authorization claim. [Sessiond](../../services/sunlight-sessiond/src/main.rs) authenticates UID 0 and exact active ID and generation, validates shape and looks up display_server. [Display](../../services/sunlight-display/src/main.rs) validates SESSION_CALLER_SESSION_SERVICE. No refusal is a grant.
* [Powerd](../../services/sunlight-powerd/src/main.rs) owns settlement policy. sunlightd supervision is separate. Keep nameserver, scheduler, IPC, Display, sessiond, PTY broker, audio, notifications, network and storage providers available while clients can still save, cancel, stop playback, finish IPC and drop descriptors. Network and SSH lifetimes can exceed graphical logout. The networkless lab cannot measure remote settlement. No global service-stop acknowledgement exists. Do not equate retained system processes with leaked application references or count a VFS reply as proof of all-service quiescence.

| Stage and owner | Entry, completion and evidence | Failure, deadline and recovery |
|---|---|---|
| Request and authorization, kernel | Button or accepted guest request, then host_received or guest_received at powerd. Only one claimed intent | Acceptance is asynchronous. A later refusal returns control to the request loop. No success until transition |
| Preparation, powerd | Session endpoint and LIST, 500 ms per timed lookup or call. No record or Stopped permits continuation. Stopping resumes status polling | Missing endpoint, transport or malformed summary fails closed. No synthetic empty Desktop |
| Notify and drain, sessiond and Display | session_drain_begin, application_close owner snapshot, then applications_settled only on zero. Display excludes system and Desktop windows. It sends normal close flags and allows tracked owners to show dialogs while restricting new owners | 250 ms Display call nested in a 500 ms session call. Sessiond's ordinary Display name lookup itself has no explicit timeout. Powerd polls at 100 ms within a shared 5 s budget. Cancel intent 0 clears tracking when delivered. No kill or automatic discard |
| Client completion, Display | process_is_alive **or** any window still owned keeps a PID pending, even after last-window detach. Subsequent polls reuse the snapshot. Display does not identify a save, busy worker or veto separately | PID tracking is weaker than an incarnation token. A pending owner at expiry is unconfirmed, never proof of user refusal. A lost cancel reply cannot establish restored admission |
| Logout, sessiond | session_logout_requested after accepted LOGOUT. begin_stop revokes account authority and stops configured session components including optional Wayland and Pulse helpers. finalize_stop records last closure. GET of the same tuple must report Stopped, session_settled | Shared deadline, 500 ms calls. A poll can overrun the budget. Refused logout attempts drain cancellation. Already-stopping sessions can be revisited. Revocation is not reversible session restoration |
| Services and VFS | kernel_entry, before inventory, storage_dispatch. [Copied channel](../../kernel/src/ipc/vfs_registration/file.rs) needs service references retired. [Ring 3](../../services/vfs_server/src/directory/attachment/native.rs) requires retained work empty, files settled and no unresolved DMA | Outstanding final CLOSE, detached operations and pins remain real obligations. Queue expiry can prevent dispatch. Do not infer mutation cancellation from a timeout. No general rollback once kernel settlement starts |
| Filesystems and devices | SETTLE_SHUTDOWN calls settle_attachments and unmount with shutdown=true. Existing backend sync and release order applies. Service settlement complete, storage_reply errno=0 and [inventory](../../kernel/src/vfs_n1j_test.rs) required on retained path | Errors, recovery latch, non-vacant authority, committed binding, retained data, pending IO, flush or mappings block success. Persistent fences survive refusal. No forced unmount, repair or late automatic retry. Without retained transport the conditional barrier is absent |
| Transition and observation | ACPI S5 register write and normal QEMU exit, or reset register path and fresh boot markers in the same process | No guest acknowledgement after power loss. A transition marker alone is insufficient. Preserve a stuck guest and its logs for inspection |

[Text Editor](../../sunlight-edit/src/main.rs) routes close_requested through try_close. A clean tab can finish, a dirty tab presents Save, Discard and Cancel. A failed save retaining dirty state cancels quitting. An already open dialog remains authoritative. Worker-only state outside the window snapshot still has to release any storage references. A dialog timeout with independently verified dirty state belongs in protection tests. An unexplained empty-session refusal always breaks the reliability sequence.

[Storage contract](STORAGE-CONTRACT-01.md) covers explicit file and directory synchronization and device completion within its documented backend limits. Shutdown cannot save application-private edits. The before and terminal inventories are distinct from the mount census. A detached disposable disk exercises empty shutdown obligations, not a dirty mounted writeback at S5. Retained queue pages are a controller reserve. No new cache negotiation, mount identity, IPC layout, filesystem policy, installer or MINIX default.

## Installed environment and reproducibility

* Protected daily VM e44cea13-571a-4ca5-99f5-d9b683f4869f was running generation 63 and excluded. No VMware, Server, daily-use or prior qualification image was deployed to. A private qcow2 child in .vfs-lifecycle-01.bootstorage.shutdown uses the stopped generation 7 disk read-only as its backing file. [Parent digests](shutdown-lifecycle-01-evidence/parent) matched historical stopped values. Private copies of the disposable media and matching manifests were used. No new installation. UUID 33322da4-9377-4aef-a40a-660c2230977d, installation 1431a452-6a67-413b-bf3d-4af52f511d4c, BIOS Q35 TCG max, two CPUs, 4096 MiB, no NIC, std VGA, file UART and private QMP. Host had 170 GiB available initially.
* [Clean generation 9](shutdown-lifecycle-01-evidence/version.json) is 1d274cf37a03bb6583b2bcc87c347d0be8b44440, profile alpha-minix. Build ID 47b2996c2fe4deab5fe3670adddedea8576b673ed4bd29b90a921d5d2e5d684f. ELF 83a18da651a3e750b2ab428f8619de70c528c9655e42062a612b723e7707daac, resources dec97e6a1a130060e0eef852e59fcbdbe3afdf884c1c6ffacc8e6aa91e473dff. Used the archived [artifacts-only recipe](boot-storage-01-evidence/build.sh), including MINIX_RW, STORAGE_TRACE, VFS_MOUNT_ID_TEST and VFS_LIFECYCLE_TEST, separate temporary staging manifests and [incremental deployment](shutdown-lifecycle-01-evidence/deploy) under the private running lock. Later qualification-driver and documentation commits do not change guest source.
* [Block query](shutdown-lifecycle-01-evidence/blocks.json) verifies 4 GiB IDE system disk, read-only guard, writable VirtIO test.raw, MINIX PARTUUID 87F4AE80-8AA5-4F51-894F-8EA307C48902 at sector 2048. Direct IO and flush enabled throughout. Effective writeback off on IDE and on for VirtIO despite the directsync launch spelling. The fstab boot gate is required. The experimental test mount is noauto and selected manually. Audio tests add an independent [auxiliary FAT disk](shutdown-lifecycle-01-evidence/audio-blocks.json) and QEMU HDA with no host audio sink.
* [Before](shutdown-lifecycle-01-evidence/checked.txt), [installed](shutdown-lifecycle-01-evidence/installed.txt) and subsequent inspections use the [non-repairing procedure](shutdown-lifecycle-01-evidence/offline). The first inspection used native3a expectations on a native3b volume and failed a fixture check. The matching read-only verifier and allocation audit passed on the same extracted digest. The sandbox denied a QMP socket bind on the first launch, before guest entry. These events are outside the power-request denominator.
* Baseline and diagnostic use [extended.py](boot-storage-01-evidence/extended.py) desktop mode, including its explicit retry on a logged refusal. The [shared installed driver](../../tools/minix/installed_shutdown.py) uses the same launch profiles, root lab login, fixture placement, fstab, visible-window and on-ready checks. Run from repository root with SUNLIGHT_VM_DIR and SUNLIGHT_MINIX_INSTALLATION set only for a matching disposable child. Arguments are a new output directory, installed generation, action and count. The ledger records raw serial and version digests, guest markers and results. Individual extracts keep only selected lifecycle events. Tool completion and guest outcomes are independent. Local full logs remain in target/shutdown01. No document text, credentials or application arguments are needed in the extracts.

### Hosted regression

[Commands](shutdown-lifecycle-01-evidence/tests), [counts](shutdown-lifecycle-01-evidence/counts), [executions](shutdown-lifecycle-01-evidence/executed), [toolchain](shutdown-lifecycle-01-evidence/provenance.txt) and [diagnostics](shutdown-lifecycle-01-evidence/diagnostics.txt). Offline x86_64-unknown-linux-gnu. 1,378 Rust executions passed excluding a repeated 17-test supervision filter. The first 1,060 names match BOOT-STORAGE-01 with multiplicity. The additional 41 baseline cases are sunlightd 34, persistent boot mount 3 and clock proof 4. The timekeeping filter itself matched zero. The [registry test](../../sunlight-fs/src/vfs/storage_tests.rs) executes 100,000 lifecycles. Reverted only the generated FD harness lockfile version churn.

Added coverage includes sessiond 27, Display 132, Text Editor 18, Terminal 96, powerd 2 and power request latch 2. Three fixture-dependent VFS cases ran separately through the existing writable harness. Display skipped six opt-in benchmarks/image tests, Edit two samples and Terminal three optional cases. Standalone Display initially lacked DamageRegion::publication. The documented sunlight-ui/app feature passed. [Failed compile diagnostics](shutdown-lifecycle-01-evidence/build-errors.txt) retained. Suites ran across the investigation, with unchanged storage suites starting on generation 7 source and focused lifecycle tests on changed modules. This was not a workspace-wide retest at one commit.

## Native results

The designated 30 cold boots in ledger order are **confirmed/1–10**, **menu/1–10**, **idle/1–5**, **apps/1–2** and **closed/1–3**. Each received exactly one machine request. All matched the clean installed identity, fstab, TTY readback, visible Desktop, application settlement, logout, VFS receipt and final vacant inventory. Ten Terminal commands each had two interactive tabs and a positive response to the visible end-sessions prompt. Every trace contains two PTY destroys. Ten Vortex requests used both confirmation clicks. The remaining ten used the supported ACPI fixed button after ordinary activity, including Files with Calendar and explicit Files close before power-off. A second confirmation click or answering an application is not another machine request. Sixteen inconclusive polls in eleven acceptance cycles were resolved inside the original request.

[apps/2](shutdown-lifecycle-01-evidence/apps-2.txt) used manual QMP observation. The client registered Calendar PID 57, but Display abbreviated its visible title. The harness waited for a longer string. The PID, first draw, visible event and readiness were checked before the single button. Both owners were reaped, storage settled, S5 was written and QEMU exited. The driver still reported its title error. No host duration for this case. Subsequent tooling joins registration and visibility by PID.

Earlier generation 9 controls button, loaded and exit account for ten more successful first requests. The following Terminal setup waited for a PTY-SLOT marker absent in this profile. The driver exited before a power request and the guest disappeared without S5. With the prompt marker corrected, tabs/1 left the end-sessions question unanswered. The live Terminal owner remained pending through timeout and the host driver ended without S5. Retain this as an unsuccessful request with no direct prompt capture. Both incidents break continuity. [First](shutdown-lifecycle-01-evidence/interrupted.txt) and [second](shutdown-lifecycle-01-evidence/tabcheck.txt) offline checks passed. The driver now retains an uncompleted guest for inspection.

[Warm run](shutdown-lifecycle-01-evidence/warm-1.txt) used one QEMU process without -no-reboot. Ten Terminal reboots passed. Each had session and PTY teardown, pre-reset inventory, storage success, reset attempt, new installation and payload markers, fstab, and a visible Desktop. Eleven matching sets of boot markers and ten PTY destroys. The last Desktop reached S5 separately. No host reset. No claim for an active persistent writer across restart or a physical reset fallback.

### Application behavior

* [Editor](shutdown-lifecycle-01-evidence/editor-1.txt) remained live after a five-second timeout with the Save changes dialog and no logout. Escape returned to the modified buffer. The original automated text match failed because only part of the rapidly typed scratch input had appeared. Manual inspection verified the dirty buffer. Ctrl+S opened a new dialog, the temporary root save completed, and a second button closed the clean editor and reached S5. A separate [persistent save](shutdown-lifecycle-01-evidence/save-1.txt) used a copied 18-byte test document on mounted MINIX. The editor displayed Saved after Ctrl+S. The live attachment settled at shutdown. [Independent verification](shutdown-lifecycle-01-evidence/saved.txt) found inode 15 distinct from source inode 2 and verified exact bytes. This tests a new copy and an unchanged-content save.
* The media/1 launch reported a file-open error on the built-in path and was shut down normally without playback credit. [Playback](shutdown-lifecycle-01-evidence/play-1.txt) used the existing six-second WAV fixture copied to a private FAT partition. DMA progressed before the request, 39,362 frames had been consumed during drain and the active lease was synchronized and released. No audible-output claim.
* The clients/1 title expectation was stale. Control Panel was visible as Sunlight System Settings and shut down on one manual button. [Additional clients](shutdown-lifecycle-01-evidence/more-1.txt) confirms Alt+F4, window detach and process exit before shutdown for Control Panel, Rappid Rabbit, Wise Owl and Sunlight Scene. No browsing, inference, video playback or persistent Wise Owl service qualification.

### Timing and resources

[Distributions](shutdown-lifecycle-01-evidence/performance.json) in milliseconds, nearest-rank p95. Guest markers are quantized. Zero means the same observed tick. The host clock spans final input initiation to QEMU exit observation, including input and client confirmation time. Guest totals start at the actual button or guest_requested and end immediately before the S5 register write.

| Interval | n | Minimum | Median | p95 | Maximum |
|---|---:|---:|---:|---:|---:|
| Powerd receipt to drain | 30 | 0 | 0 | 30 | 30 |
| Drain | 30 | 0 | 220 | 2820 | 2820 |
| Logout request marker to Stopped | 30 | 100 | 100 | 120 | 120 |
| Storage dispatch to reply | 30 | 0 | 0 | 10 | 10 |
| Reply to S5 marker | 30 | 0 | 0 | 10 | 10 |
| Guest total | 30 | 130 | 570 | 3170 | 3250 |
| Host observation | 29 | 415.7 | 1249.1 | 3641.8 | 3876.9 |

There is no standalone service shutdown timer, separately timestamped filesystem-only interval or observable guest time after the final write. Storage time combines service, filesystem and controller work. No comparison to boot latency. The 30-cycle distribution uses detached disposable storage. The active MINIX and FAT controls are separate.

All 30 pre-Desktop readbacks released to 192,166 heap bytes. The manual census includes four retained global handles and zero service rows, description refs, stat/file slots, detached calls and pending closes. Display owner snapshots and process reaps cover application drain. VFS accounting events are last observations, not synchronous snapshots at every stage. A typical idle run had 194,098 bytes with session state, 194,059 after runtime retirement and 194,059 at service settlement. Kernel entry and final inventory both show zero service descriptions and references in the acceptance sequence. All final parents were vacant, zero blocks, mappings, retained data and flush obligations, no transport pending or unresolved lease, 20,480 bytes retained per controller. Registry reference 26,136 bytes was not remeasured at every transition. No direct all-process FD census or device power-down measurement. These limits prevent broader service or hardware claims.

## Refusal, endurance and integrity

[Prompt observations](shutdown-lifecycle-01-evidence/prompt-observations.txt) contain only UI labels and local capture digests. The [controlled Terminal refusal](shutdown-lifecycle-01-evidence/protect-1.txt) reproduced the two-tab timeout with visible confirmation. Answering No restored interaction. A third tab opened and reached a prompt. A new shutdown with Yes destroyed three PTYs, retired the client and reached S5. This supports a confirmation explanation for tabs/1 but does not replace the missing capture there. The [TTY command](shutdown-lifecycle-01-evidence/tty-1.txt) submitted through the same latch and reached the VFS barrier without an active graphical session. No Server credit.

[Endurance](shutdown-lifecycle-01-evidence/endurance.jsonl) used 912.306 host seconds of TTY filesystem activity followed by Desktop activity in the same boot. All 62 mount, overlap, readback, detach and empty inventory rounds released to 192,166 bytes. The paired writers completed 1,000 verified writes, 1,000 file syncs, 200 chmods and 204 directory syncs. [Last census](shutdown-lifecycle-01-evidence/endurance-census.txt) shows zero mount handles, inode references, service rows, refs, detached requests and cleanup slots. The Desktop then opened and closed Files and two Terminal tabs, and played the local WAV. The [single button](shutdown-lifecycle-01-evidence/endurance-1.txt) at 949380 ms led to two missed polls, completed drain at 950510 and S5 at 950640. Lease 63 synchronized and released. Both controllers were idle. The phases were sequential. Continuous simultaneous graphical load for fifteen minutes was not measured.

The [post-workload check](shutdown-lifecycle-01-evidence/endurance-check.txt), [offline inspection](shutdown-lifecycle-01-evidence/after.txt), [cold reopen](shutdown-lifecycle-01-evidence/cold-1.txt) and [final inspection](shutdown-lifecycle-01-evidence/final.txt) verified qcow2, GPT, five ESP payloads, FAT32, auxiliary WAV comparison, Linux read-only MINIX inspection and fsck. MINIX allocation rose from 14 inodes and 14 data zones to 15 and 15 for the deliberate proof copy. No indirect zones or zero-link inodes. The last cold boot read the file through the shell and editor, then settled the mounted disk. The qcow2, guard, MINIX and FAT hashes matched across that cold boot. All seven parent digests remained unchanged. The private overlay is stopped and retained. No repairs, crash consistency, physical power-loss or hardware durability credit.

## Request accounting

| Cohort | Cold launches | S5 requests | First successes | First refusals/timeouts | Later successes | S5 exits |
|---|---:|---:|---:|---:|---:|---:|
| Generation 7 | 5 | 8 | 2 | 3 | 3 | 5 |
| Generation 8 | 5 | 9 | 2 | 3 | 3 | 5 |
| Generation 9 | 53 | 54 | 49 | 3 | 2 | 51 |
| Total | 63 | 71 | 53 | 9 | 8 | 61 |

The 71 shutdown requests consist of 62 initial requests and nine later requests. One later diagnostic request also failed. Ten guest restart requests are additional. Count the last S5 of the warm run once. One generation 9 launch never issued a request. One ended after the unanswered Terminal timeout. Neither received S5 credit. Two generation 9 refusals were independently demonstrated protection cases. The unobserved prompt remains separately counted. No retries or protection tests were included in the 30-cycle acceptance sequence. All initial requests in that sequence succeeded. No host-forced exit was used for acceptance.

## Qualification matrix

| Mandatory gate | Status | Scope |
|---|---|---|
| Existing architecture audit | PASS | Source and installed dispatch |
| Historical refusal investigation | PASS | All 72 serial hashes and 13 event sequences. Original inner code unavailable |
| Application lifecycle contract | PASS | Window snapshot, owner exit and cancellation |
| Canonical dependency ordering | PASS | Interactive clients through powerd, early direct exception |
| Confirmed defect correction | PASS | Matched deadline, single-request recovery and ten gated resets |
| Legitimate refusal behavior | PASS | Terminal and editor with UI evidence |
| User-data protection | PASS | Save, cancel, persistent readback |
| Session settlement | PASS | Stopped and logout on accepted Desktop requests |
| Service settlement | PASS | Session helpers, PTY teardown where exercised and mandatory VFS reply. No global service-stop claim |
| Storage settlement | PASS | Vacant inventory including attached MINIX and FAT controls |
| Final-close regression | PASS | Hosted and repeated installed releases |
| Resource accounting regression | PASS | Zero outstanding test obligations |
| Mount identity regression | PASS | 100,000 hosted cycles and installed fixture |
| Clean-source provenance | PASS | Generation 9 staged, installed and running match |
| First-request Desktop shutdown | PASS | 30 consecutive cold Desktop cycles, 29 automated and one manual observation |
| Supported shutdown entry points | PASS | Ten menu, ten Terminal, ten fixed button and separate TTY |
| Warm restart | PASS | Ten consecutive guest resets |
| Installed boot regression | PASS | Required publication and visible acceptance |
| Focused post-activity shutdown | PASS | 912 s filesystem workload, then Desktop and live playback |
| Independent offline integrity | PASS | Before and after cold readback |

**Decisions.** First-request Desktop PASS for the stated installed profile and procedures. The reproduced false refusal is resolved. Exact historical attribution remains inferential. Legitimate refusal and user-data protection preserved. Warm restart PASS. Installed Desktop boot, mount identity, storage contract and VirtIO audit retain PASS within scope. Final-close and resource accounting remain CLOSED. Server shutdown NOT_RUN because no verified isolated Server installation was available. Storage-error (10/14), native cancellation, authorization and MINIX-04 remain BLOCKED. MINIX remains experimental. Installer defaults are unchanged.
