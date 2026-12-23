# SUNLIGHT-UAC-GUI-01A — Protected graphical filesystem authorization

**UAC-GUI-02 readiness: NO-GO.** This change is confined to the
`SUNLIGHT_UAC_GUI_QUALIFICATION=1` image. Default Alpha still refuses
graphical consent. Administrative application launch and remote elevation remain
disabled. See [GUI-01](sunlight-uac-gui-01.md) for the original candidate and
the remaining process launch prerequisites, and [VFS-03](sunlight-uac-vfs-03.md)
for the existing single-operation contract.

## Trust boundary

| Owner | Responsibility in the protected state |
| --- | --- |
| Kernel | Stamps service and application identities at image publication, protects endpoint registration and framebuffer authority, validates synchronous IPC peers and the live Account row, and mediates SHM capability transfer. The graphical protocol does not add a privileged process or launch path. |
| Session Manager and Account | Own the local session, generation, activation, suspension and revocation. The authenticated TTY supplies the desktop session reference at framebuffer handoff. Remote registrations are ineligible for the fixture. |
| Keyboard, AUX and USB input services, TTY | Hardware input and decoding remain trusted. TTY authenticates the sources; Display accepts keyboard and pointer input from the trusted TTY. TTY requests a positive Display acknowledgement before changing VT on Ctrl+F1 and consults Display before launching the existing Ctrl+T and Ctrl+E applications. Mandatory session teardown still returns output to TTY. |
| Display | Owns protected presentation, cursor, keyboard focus, selection and credential entry. It renders an opaque background and its own card before considering any client content. An app window, popup, notification, shell overlay or ordinary surface commit cannot contribute pixels to that scene. |
| UAC | Owns the fixed queue, binds each entry to the active local desktop and exact renderer at enqueue, and verifies the request and reviewer after administrator authentication. The password uses the existing verifier and temporary SHM transport. |
| VFS | Owns the immutable target check, single mutation admission and publication. No change to requester credentials, capability profile or file descriptors. Already admitted work can settle after authority withdrawal; no replay or automatic retry. |

Display enters protected input before submitting the first scene. It cancels
the window switcher and ordinary drag/capture, discards queued client input
and clears app pointer button snapshots. App event polls continue to report
window validity and lifecycle, but return no focus, key bitmap, new mouse
position, button edge or wheel over the protected interval. Physical keys and
buttons held at dismissal remain quarantined until released. Applications
may continue to run, commit frames or change the underlying window stack.
The scene remains independent of those surfaces, including their focus.
New Display mode previews are refused while protected, and a pending preview
prevents authorization. The password is gated on successful Display
submission and the physical Ctrl+Alt+A chord; modifier presses before the
complete chord may already have reached the previous app.

Lock and mandatory teardown clear the credential buffer. Only a lock
presenter authenticated by Mezzo receives lock input after the transition.
Background applications receive no clipboard transfer from the authorization
frontend. The password, its length and its edits are absent from the
displayed buffer and the added diagnostics. Display and UAC clear and release
the secret transport. Ordinary client SHM represents its own surface; no
guest screenshot RPC for the protected output was found on this Display
route. This does not establish a system-wide capture policy. A privileged
driver, the kernel, hypervisor capture, physical observation and compromise
of a trusted service are outside the boundary. A similar-looking ordinary
window can still be drawn; only the physical attention path is trusted.

## Lifecycle

- Display enrolls the current session with UAC on its first eligible poll.
  Until then, requests fail closed. The oldest pending request in that
  desktop is presented first. There are eight slots shared with console
  consent and at most one live request per requester. A full queue returns
  Busy to the ninth caller; it does not evict a request.
- Successful administrator authentication authorizes just the selected
  request. The original process must commit before the shorter of its
  deadline or 15 seconds. Wrong credentials, Escape, mouse close and
  expiry cannot authorize. Save a Copy uses ordinary requester permissions.
- Requester retirement, exec, Account suspension or revocation invalidates
  its identity or revision. UAC checks that on requests and idle sweeps.
  Enqueue-time binding means a replacement Display cannot inherit even
  requests that had never appeared. UAC restart loses all requests and old
  issuer IDs. Logout, VT or lock retirement clears the binding and queue;
  the renderer retries an unacknowledged retirement and defers re-enrollment.
- An unacknowledged per-request cancel similarly blocks presentation of a
  later request until the cancellation settles, goes stale or expires.
  Approval and VFS mutation are never retried. Reaping and a successful
  compositor submission are not evidence that a guest frame was visible.

## Reproduction and evidence

```sh
SUNLIGHT_UAC_GUI_QUALIFICATION=1 ./tools/build.sh --release target/uac-gui-01a/settled
python3 tools/test_uac_gui_01a.py target/uac-gui-01a/settled \
  target/uac-gui-01a/settled-live-kvm --full --batches 13
```

The harness injects fictional accounts into a distinct fixture ISO and uses
an installation UUID and a disposable QCOW2 for installed runs. QEMU runs
without a network adapter. The [results ledger](sunlight-uac-gui-01a-results.json)
identifies the runs, performance sample boundaries and outstanding gates.

The final image committed a create from the live ISO and a disposable
installed disk under both KVM and TCG. The full repeat ran on live KVM:
create, replace, mkdir, wrong password, mouse cancel, Escape, expiry,
ordinary copy and lock while credential entry was armed. Logout was tested
through Session Manager; a separate root fixture restarted UAC through
SunlightD while a request was queued. The old requester exited without
approval. Fresh consent after re-enrollment following UAC restart was not
tested. An independent requester kill did not settle in the probes.

Thirteen batches each filled all eight slots from distinct native
processes. A ninth process in each batch got Busy. All 104 accepted
requests appeared in registration order; five committed with the expected
PID and UID/GID, four failed authentication, and 95 were cancelled. Each
batch returned to zero outstanding and zero approved. An earlier build
cancelled an unpresented request after a metadata IPC failure during a
submission burst. Display now retries loading the same oldest request,
subject to the existing deadline and live-peer checks.

Native captures: [dark](sunlight-uac-gui-01a-evidence/dark-create.png),
[light with details](sunlight-uac-gui-01a-evidence/light-create.png),
[1024×768](sunlight-uac-gui-01a-evidence/1024x768.png),
[1920×1080](sunlight-uac-gui-01a-evidence/1920x1080.png),
[640×480 refusal](sunlight-uac-gui-01a-evidence/640x480-guard.png),
[cancel](sunlight-uac-gui-01a-evidence/cancelled.png) and
[expiry](sunlight-uac-gui-01a-evidence/expired.png). At 1280×720 both
palettes show the complete protected path, action, account and scope;
the expanded view shows the executable, UID/GID and correlated IDs.
The full repeat used the keyboard to arm and approve and the mouse for
details, theme and cancellation. On dismissal Terminal regained focus,
accepted a new command and Run opened Files. Files close was inconclusive.

For eight single requests in the full KVM run, median/p95 were
**130/220 ms** to guest Display submission and **144/213 ms** from the
host observing registration to completing the first matching QMP scanout
capture. The two clocks and endpoints differ. These samples exclude
queue wait under concurrency. Display allocator backing was 30,856
bytes visible and 30,792 bytes after normal dismissal (+64 bytes); the
262,144-byte arena was stable. UAC's logged allocator counter stayed at
zero; the queue is static. All 13 password transports reported release
on both sides and all 125 fixture processes reaped with zero residual IPC
entries. These counters do not census every kernel capability or measure
full memory residency. Two 2-second samples measured 37.0% and 36.5%
of one host CPU in the aggregate guest vCPU threads while visible and
dismissed, respectively. They do not isolate Display process CPU.

The UI currently uses native 1× metrics. The protected destination and
executable are fixed by the fixture, and the login schema admits bounded
ASCII. Long executable names, arbitrary destination paths, Unicode metadata,
fractional scale and assistive technology operation are not qualified by
the bounded fixture. A successful QMP pixel read demonstrates emulated
scanout, with timestamp uncertainty across the host serial and capture calls;
it cannot measure physical panel scanout or attribute vCPU time to Display.

The prior hosted VFS failure involving the `/etc/gitconfig` fixture is a
separate issue; no fixture fix is made here. Before UAC-GUI-02, qualify
uncovered desktop, session and lifecycle boundaries and implement the
separately reviewed launch policy, provenance and atomic publication
contract in GUI-01.
