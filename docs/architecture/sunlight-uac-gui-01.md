# SUNLIGHT-UAC-GUI-01 — Graphical authorization for one VFS operation

This development candidate extends [UAC-VFS-01](sunlight-uac-vfs-01.md),
[UAC-VFS-02](sunlight-uac-vfs-02.md) and
[UAC-VFS-03](sunlight-uac-vfs-03.md). [Desktop Run](sunlight-run-01.md)
keeps its existing administrative launch refusal. The
[results ledger](sunlight-uac-gui-01-results.json) separates observations
on the candidate from prior evidence and unqualified cases.

## Activation and ownership

```sh
SUNLIGHT_UAC_GUI_QUALIFICATION=1 ./tools/build.sh --release target/uac-gui-01/guarded
python3 tools/test_uac_gui.py target/uac-gui-01/guarded target/uac-gui-01/replay \
  --resolution 1280x720 --full --cycles 27
```

The GUI build switch also includes the existing development VFS and console
RunAs fixtures. Ordinary Alpha and compatibility do not opt in. The
graphical protocol introduces neither an administrative process grant nor a
remote review path. A native `/bin/runas --vfs-work ACTION LEAF DATA gui`
invocation explicitly requests review. No prompt is triggered by an
arbitrary VFS denial. Only the existing embedded fixture can submit a
request; eligible targets remain bounded leaves of the dedicated volatile
`/run/uac-vfs-03` mount. The requester keeps its UID, GID, file descriptors
and process authority.

| Component | Responsibility |
| --- | --- |
| Session Manager and TTY | Session Manager owns the Account session and its lifecycle. TTY forwards the enrolled desktop reference as part of framebuffer handoff. TTY also routes keyboard events from the authenticated keyboard driver and, on this profile, validates AUX and USB pointer producers. |
| Kernel | Mediates the Display-to-UAC review IPC between the root renderer with registered framebuffer authority and a live UAC broker. That admission happens at IPC call resolution, including before transfer of a password buffer capability. UAC also checks the actual synchronous caller and its process incarnation and image generation. |
| UAC | Owns the bounded queue, immutable operation, presentation metadata, exact graphical reviewer instance, authentication, decision, and approval deadline. Its graphical reviewer selects only requests matching the local desktop reference. It rechecks the request and reviewer after password verification. |
| Display | Paints the trusted layer after client content and the desktop panel. It captures keyboard and pointer input before client dispatch. There is no client surface, app-selectable trusted flag, app-supplied text, generic dialog reply, or temporary elevated window owner. |
| VFS | Owns target resolution and the mutation. It requires the original requester to commit through UAC and retains the existing checks for the live IPC chain, credentials, session revision, deadline, original VFS endpoint, exact target stamp and single use. |

## Presentation and input

`sunlight-dialogd` provides ordinary color and file pickers. Its SHM window,
client request text and normal compositor focus are appropriate for those
pickers and do not establish trusted presentation or a credential route.
The authorization surface is a separate compositor layer. Untrusted app
windows can imitate the appearance of a dialog. They cannot paint over this
layer through ordinary compositor commits or bind its decision.

The card uses the native Sunlight light and dark palettes, native UI fonts,
a gold shield, visible keyboard focus, moderate dimming and a centered
540 px layout at the current 1× scale. Tab and Shift+Tab traverse actions;
Cancel has initial focus. Escape, the close control and Alt+F4 cancel. The
password field's Enter moves focus to Authorize Once; it does not submit.
Clicking or activating Authorize Once after entering the password submits.
Technical details show executable, UID/GID, generation-qualified session
and request references and the exact rights. The card shows the complete
fixture path and fixed application name, and labels publisher verification
as unavailable. The fixture has no verified publisher or app icon. The
current wire allows bounded ASCII account names and fixed fixture paths;
these fields fit without elision. It does not yet admit arbitrary publisher
text, arbitrary length paths, or non-ASCII account names.

Before typing, the operator must press **Ctrl+Alt+A**. Display consumes that
chord via the trusted TTY keyboard route and enables entry on the current
card, or shows that there is no current local request. Ordinary window
protocol messages cannot arm the password field. Input consumes Unicode
commits and removes whole characters on Backspace. The password itself and
even its length are not painted. Only a transient shared page between
Display and UAC transports the password. The transport words contain the
request ID, and the application receives only an outcome. Display and UAC
explicitly clear their buffers and release their mappings. UAC uses the
existing native administrator credential verifier with the live passwd,
group and protected shadow records. Ambiguous or ineligible accounts,
invalid credentials and unavailable or timed-out IPC give no approval.
There is no password or decision cache. Verification is a bounded
synchronous call from Display; unrelated VFS I/O has no dialog dependency.

This is an authenticated compositor path, with the existing Display, TTY,
keyboard, mouse, Session Manager, UAC and kernel in the trusted computing
base. It does not establish separate secure desktop isolation, hostile
hardware or hypervisor protection, or a system-wide screen capture policy.
Use the physical chord and the armed UI together; appearance alone carries
no authority. Current Display metrics are 1×; native non-1× and assistive
technology interoperability are separate qualification gates.
If the output is too small for the complete review, secure attention
shows a restricted fallback surface and discards input until dismissal.

## Request lifetime

One card is active at a time. UAC selects the oldest pending request in the
desktop session and never relabels a console request as graphical. A card
closing imposes a delay before another can appear. The queue retains the
VFS-03 cap of eight entries and one per requesting process. A request
expires after 60 seconds; approval is usable once, for up to 15 seconds and
only within the original deadline. A stale, declined or expired card can
only be dismissed. Authorization issued means UAC approved the request;
the application still has to commit in VFS. A replacement destination or
bootstrapped service cannot inherit approval.
Closing after a lost cancellation reply suppresses further prompts until
UAC acknowledges cancellation, reports the request stale, or it expires.
Display retries only the idempotent cancellation, never an approval or a
protected mutation.

TTY deactivation and Display lock drop input, close the surface and retire
the old graphical queue in UAC when reachable. Process retirement, exec,
session suspension/revocation and broker retirement are checked again by
UAC. Graphical review does not cross console, remote Account registration
or desktop references. Already admitted VFS work can still complete after
withdrawal as specified in VFS-03. No persistent grants are issued.

With a file request the fixture may supply an ordinary copy destination
after the `gui` argument. In that case **Save a Copy** returns a
non-authorizing decision. The original process creates an exclusive file at
the supplied location with its ordinary credentials and waits for VFS write
completion. It never overwrites an existing file. The original protected
destination is unaffected. Directory requests and requests without a copy
destination omit this action.

## Native evidence

The KVM lifecycle replay signed in as fictional account `reviewer` and
exercised 35 requests through native Terminal at 1280×720. The three
approved operations committed under UID/GID 1001. The requesters exited
successfully only after a stale replay reply and a UID/GID comparison.
The test also exercised mouse close, Escape, ordinary copy, wrong password,
expiry and lock while the password field was armed. An installed boot and
a live boot each completed a create under both KVM and TCG; the additional
resolutions were KVM create smoke tests.
The final image adds the small display guard. It passed the 640×480
[fallback capture](sunlight-uac-gui-01-evidence/small-screen-guard.png)
and dismissal check, and repeated a successful create at 1280×720.

Native captures: [dark create](sunlight-uac-gui-01-evidence/dark-create.png),
[light create](sunlight-uac-gui-01-evidence/light-create.png),
[replace](sunlight-uac-gui-01-evidence/replace.png),
[mkdir](sunlight-uac-gui-01-evidence/mkdir.png),
[details](sunlight-uac-gui-01-evidence/details.png),
[cancel](sunlight-uac-gui-01-evidence/cancelled.png),
[expired](sunlight-uac-gui-01-evidence/expired.png),
[committed](sunlight-uac-gui-01-evidence/authorized.png),
[1024×768](sunlight-uac-gui-01-evidence/1024x768.png) and
[1920×1080](sunlight-uac-gui-01-evidence/1920x1080.png).

Request registration to the Display submission marker was 10–230 ms
(median 130 ms). This measures guest presentation submission, without
panel scanout. Display recorded 30,856 bytes of allocated heap backing
while visible and 30,792 after each ordinary close; its 262,144 byte heap
arena held steady. UAC returned to zero outstanding requests and approvals
for every cycle. Both peers released all four password mappings. All 35
requesters reaped with zero IPC entries requiring cleanup. These observations
cover the allocator and instrumented resources; they do not measure full
RSS or kernel-wide IPC inventory. Two 2-second samples measured about
39% of one host logical CPU in the guest vCPU threads while visible and
31% after closing. The rest of the guest was active, so this does not
attribute the difference to Display or constitute a per-service CPU bound.

## Prerequisites for UAC-GUI-02

1. Qualify the graphical trust boundary under focus and scanout changes,
   concurrent local and remote sessions, lock, logout, suspend/resume,
   explicit revocation, input and renderer restart, and stale IPC. Verify
   that an untrusted client cannot receive the attention chord or armed
   input, register the trusted endpoints, or acquire the compositor layer.
2. Define a versioned system policy catalog for immutable executable
   provenance and each bounded administrative process profile. Define what
   happens to unsigned and mutable images, how publishers are verified, and
   which Account roles may authenticate and approve each profile. Preserve
   the separate RunAs identity selection path.
3. Add a typed Run-to-UAC request that pins process incarnation, image and
   arguments, active session epoch, launch target identity and exact rights.
   Display only system-owned values. Define denial, timeout and ordinary
   launch fallback as separate outcomes. Remote use requires a separate
   policy and remains disabled.
4. Define an atomic native publication contract. Consume a single-use launch
   grant at publication, revalidate session, image, policy and expiry, and
   specify UID/GID, capabilities, environment, descriptors, IPC access,
   process lifetime and revocation as independently enforced fields. Do not
   convert a VFS operation approval into a process grant.
5. Repeat native regressions on default and opt-in images and qualify
   process publication failures, cleanup, expiry, replay, restart and
   resource bounds before enabling any administrative control in Desktop
   Run. Resolve or explicitly gate the remaining graphical evidence in the
   results ledger.
