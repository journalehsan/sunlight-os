# Clock operations

The kernel identifies the managed timed image at spawn. ClockPeer checks
the active Account session, its original login participant and issuer, and
the live synchronous call from the client to UAC. At timed it also checks
the live UAC to timed call. The call itself carries the single operation
and value; no reusable grant is issued. The kernel owns peer provenance
because userspace cannot inspect pending call generations or session rows.

UAC chooses the review and verifies the credential. In Alpha, a qualifying
active Account session can request `SET_AUTOMATIC`. UAC accepts only explicit
`0` (off) or `1` (on) before prompting. Each request needs fresh approval
from the same unique local UID:GID `0:0` account used for manual UTC (the
shipped root account). A `0:0` requester must reauthenticate; an ordinary
requester needs that account's approval and retains their own identity.
UAC refuses missing, ambiguous or invalid approver records, failed credentials,
and verification results other than `0:0`.

UAC uses the existing trusted interactive path and forwards the original
operation and exact approved value to timed in the live synchronous call.
The console and supported SSH prompts use foreground byte input. Cancellation
ends the request without dispatch. If a trusted prompt is unavailable, UAC
returns `ERR_FRONTEND` without dispatch. There is no unattended override.
Only timed persists the schedule and steps UTC. Timezone selection is
independent. Status queries, Sync now, forced NTP, manual UTC and startup
configuration loading keep their existing behavior. Explicit synchronization
does not enable scheduling.

Separate follow-up: the shared credential verifier uses the first matching
parsed shadow entry. Review duplicate shadow-entry handling separately.

The managed timed image is the only source of OPEN_TIMED. VFS checks
the exact /state/timed.cfg path on the trusted state mount before opening
and again during resolution. The one-byte value is written in place and
synced before the running scheduler changes. A write or sync failure leaves
the running schedule unchanged. A failed sync does not establish that the
old on-disk value survived the in-place write. This does not grant storage
administration or access to another service's state.

Native qualification for the Alpha schedule approval remains pending until
the exact candidate payload can be safely deployed: direct `SET_AUTOMATIC`
rejection, successful persistence and reboot readback, and Sync now with
scheduling off.

## Installed QA

Generation 18 (a1945ea03933) used the scene output, Other login, user
1000:1000, and /home/user on 27071291-96d8-418a-91c4-805a150bbcb9.
Before opening Settings on separate boots, Vortex rendered wallpaper1.simg
and then Pictures/amber.simg with Fit and 24-hour time. The latter was a
copy of the bundled 02_amber_dunes.simg. Global search for sound opened
Sound. All sidebar pages rendered at 1280x720. The initial 1918x1099
scanout was skewed. Thumbnail lookup returned unavailable; sunlightd
disables the thumbnail unit. After Settings exited, Bing reached TCP 443
and failed TLS with InvalidCertificate(UnknownIssuer). Wallpaper 1 remained
selected. Daily was switched off and verified false before reboot.

Generation 19 (8174204a66eb) rejected the first state write. The console
showed no input echo, Escape cancelled and incorrect credentials produced
error 10. Approval stepped UTC to 1798186900. Explicit NTP restored
1798186934, with automatic sync on, UTC zone and no RTC update.
SSH refused interactive review. Direct forced NTP was denied.
Direct native `SET_MANUAL_UTC` rejection and verification that UTC remains
unchanged are still pending.

## Protected editor save

Note's save_to_file_atomic may fall back to a direct write. The opt-in
VFS consent fixture covers a single lowercase leaf and at most eight bytes
on its own protected tmpfs. It cannot authorize Note's save. A supported
commit must consume one grant for an immutable staged payload, pinned
parent, exact leaf, mount and expected destination identity/version in
the same VFS transaction. Reject symlink redirects, changed targets and
Save As without a fresh review. Do not fall back to direct write.
