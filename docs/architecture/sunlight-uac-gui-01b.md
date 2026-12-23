# SUNLIGHT-UAC-GUI-01B — Protected authorization lifecycle

**UAC-GUI-02: NO-GO (December 23, 2026).** The native lifecycle tests
below qualify filesystem consent only. Display and input recovery, complete
capture isolation and resource attribution remain open, as do the separate
[launch prerequisites](sunlight-uac-gui-01.md#prerequisites-for-uac-gui-02).
No graphical administrative launch or remote elevation was enabled.
Ordinary Alpha refused graphical consent in a fresh guest.

See [01A and its existing coverage](sunlight-uac-gui-01a.md),
[01B results and inventories](sunlight-uac-gui-01b-results.json) and
[filtered serial receipts](sunlight-uac-gui-01b-evidence/receipts.txt).
The ledger records the actual guest ISO hashes, including per-run random
fictional account hashes. Raw attempts stay in target/uac-gui-01b.
All runs used new disposable live guests. No developer VM or existing
SSH state was attached. Installed media, TCG and suspend were not rerun.

## Request and operation lifetime

A test-only runas parent spawns its own requester and reads readiness
from its stdout pipe. It signals only that child. The delay schedules the
interruption; the recorded event order establishes which state was reached.
This replaces 01A's inconclusive name-based killall probe.

| Run | Observed boundary | Settlement |
| --- | --- | --- |
| queued | 72:1 on screen, 72:2 behind it, depth two | PID 49 killed, 72:2 retired without presentation; head cancelled normally; 72:3 committed |
| visible | 70:1 submitted, before attention | PID 47 killed, request retired; 70:2 committed |
| armed | 69:1 armed with fictional input, no decision | PID 47 killed, request retired; 69:2 committed |
| apply | 69:1 approved, synchronous APPLY reached VFS with live relay | PID 47 killed; relay became invalid, consumed result 8, no publication; 69:2 created the same target |

The APPLY fixture pauses **before publication** on the reserved test create
(z, probe), bounded at 600 ms, and leaves the existing live check and
private staging path in place. It does not establish rollback after
admission. No interrupted request was retried. Each killed process exited
with 137 and reaped with zero residual IPC entries. Prompt dismissal was
explicit; the new request required new attention and authentication.
Visibility here denotes Display submission, not physical scanout.

## Session authority and recovery

Session Manager registers a suspended Account row using a one-use proof.
Its state loop activates starting/running/degraded sessions, suspends
other nonterminal states, and revokes stopping/stopped/failed sessions.
The kernel checks the owner and exact session ID/epoch under scheduler
and broker locks. Suspension changes the launch revision and drops grants;
REVOKE removes the row and scoped grants. Activation cannot recreate it.
Issuer or owner retirement also removes the row. See
[transitions](../../kernel/src/capability/sessions.rs),
[identity validation](../../kernel/src/capability/sessions/vfs_consent.rs)
and [Session Manager](../../services/sunlight-sessiond/src/main.rs).

There is no Account push to the graphical queue. UAC inspects live
identities during dispatch and idle sweeps; Display polls GUI_NEXT at
200 ms and disarms on loss of the pending request. TTY activation and
deactivation and explicit GUI_RETIRE handle desktop handoff separately.
The lifecycle build adds a root-only, generation-checked sessionctl
fixture action through Session Manager. It executes the existing REVOKE
without begin_stop or logout. In revoke2 the armed request retired,
queue and grants cleared and session count fell from one to zero.
The first run used a stale sessionctl (exit 2); the kernel build now
rebuilds this embedded client on profile transitions.

| Component | Qualification and dependency |
| --- | --- |
| UAC | restart4: sunlightctl restarted the supervised unit while armed. Old issuer 66 and requester retired, no approval, zero Account rows. Vortex logout, TTY handoff and fresh login produced session 2:1; new issuer 103 committed request 103:1. No old authority was restored. |
| Display and renderer | The authorization renderer is part of init-launched sunlight-display. A sunlightd ordering alias supplies no restart unit. Recovery requires supervised trusted launch, framebuffer/scanout re-acquisition, TTY session and input reattachment, invalidation of old surfaces/endpoints, client reconnection and fresh reviewer enrollment. Unqualified. |
| GPU surface service | sunlight-gpu-comp is supervised but does not render the protected card. It reaped and registered again. The intact Display request remained pending until explicit cancellation, followed by fresh approval. This is not renderer replacement. |
| Input | Init starts sunlight-kbd, sunlight-mouse and sunlight-usb-mouse; the kernel starts TTY. No supported sunlightd replacement chain for IRQ/device ownership, authenticated endpoint refresh, held-input reset, fail-closed interruption and TTY/Display rebinding. No forced replacement. |

The initial restart smoke stopped at re-registration. A subsequent shell
logout command did not complete after authority loss. The first Vortex
relogin script tabbed to reboot and was rejected as evidence. The passing
run used the retained password focus without reboot.

## Trusted desktop and SSH

The 01A trust boundary remains: trusted input services through TTY,
Display-owned attention and rendering, kernel-checked reviewer identity
and framebuffer authority. The native test observes normal EVENT_POLL
replies after client ownership checks. It checks no key, bitmap, focus,
pointer ownership, changed position, buttons or queued event; Terminal
and shell kept polling. Counts are sampled PID changes, not total polls.
The hosted Display test exercises queued input removal and held key and
pointer quarantine through release. No secret, key values or edit lengths
were exported. Other capture paths, physical devices, endpoint replacement,
all possible consumers and imitation windows remain unqualified.

ssh4 used the development worker, a new SUNSTATE snapshot, pinned OpenSSH
client and loopback forward. Local root 1:1 and remote UID/GID 1000,
PID 48, session 2:1 coexisted. Remote help and sysfetch returned during
armed local consent; no local fictional input or credential prompt appeared
in the observed stream. Local dismissal restored Terminal and a second
request was armed. Explicit local revocation retired it without logout;
remote help still worked, then normal exit retired the remote session.
Rows were 1 → 2 → 1 → 0. No implicit grant or approval was observed.
This covers ordinary shell traffic, not every remote request or capture
path. Earlier restricted-network and unsized PTY attempts failed to
establish a shell; another run missed the expected pwd output.

## Desktop and resource settlement

desktop5 exercised Run, Files, Calculator, Edit and Terminal before and
after armed dismissal. Run launched applications and closed by Alt+F4.
Files opened a second instance with Ctrl+N; Alt+F4 closed the second
while the first remained, then Ctrl+Q closed the first. Calculator received
digits. Edit cancelled a draft close then confirmed discard. Terminal
opened two tabs and closed; five PTYs and shell reaps across the run.
Each closed app required matching window detachment, zero exit, reap,
cleanup and Display removal. Earlier attempts missed Edit OCR, the text
cursor, Run's suggestion dismissal or the moved dialog. The gate now
tracks native cursor sprites and locates the dialog from scanout.

Two independent mixed guests each ran three eight-slot FIFO batches
with a ninth Busy each time: 48 accepted, two approved replacements,
two wrong passwords and 44 explicit cancellations. Each batch returned
to zero outstanding and approved. Matching before/after samples in each
guest: one session, zero receipts and Account/auth grants, 37 endpoints,
70 endpoint capabilities, eight SHM objects, two Display maps, zero UAC
maps. Terminal lost and regained focus. Display arena stayed 262144 bytes;
mixed2 backing was 30856 visible and 30792 dismissed. The ledger records
other samples separately. Desktop5 changed from 13 to 15 SHM objects with
one fewer open window; restart4 recovered with nine versus eight. Those
differences are unresolved, not proof of either leakage or full settlement.
These are table counts and per-request reap observations, not all capability
references, IPC queues or memory residency.

01A's light/dark and keyboard evidence remains applicable; keyboard
approval and cancellation were repeated. The fixture still uses 1×,
fixed paths and bounded ASCII identities. No 125/150/200%, arbitrary
long path or Unicode claims.

## Reproduction

Build serially. Use a fresh output directory for each invocation. The SSH
profile requires the qualified [development worker](sunlight-ssh-2d-1.md)
in the release staging directory. The final harness includes the sessionctl
packaging correction; c2 predates it and was not used for successful revocation.

```sh
export SUNLIGHT_UAC_GUI_QUALIFICATION=1 SUNLIGHT_UAC_GUI_LIFECYCLE_TEST=1
./tools/build.sh --release target/uac-gui-01b/local
python3 tools/test_uac_gui_01b.py target/uac-gui-01b/local target/uac-gui-01b/new-armed armed
SUNLIGHT_SSH_DEV=1 ./tools/build.sh --release target/uac-gui-01b/network
python3 tools/test_uac_gui_01b.py target/uac-gui-01b/network target/uac-gui-01b/new-ssh ssh
unset SUNLIGHT_UAC_GUI_QUALIFICATION SUNLIGHT_UAC_GUI_LIFECYCLE_TEST
./tools/build.sh --release target/uac-gui-01b/default
python3 tools/test_uac_gui.py target/uac-gui-01b/default target/uac-gui-01b/new-default --expect-disabled
cargo test --target x86_64-unknown-linux-gnu -p sunlight-display -p sunlight-ui --features sunlight-display/uac-gui,sunlight-ui/app
```

Other local phases: queued, visible, apply, restart, revoke, gpu, desktop,
mixed. The hosted run passed 129 Display tests (six ignored), 294 UI
tests and five UI doctests. No new supervisor or launch policy was added.
