# Clock operations

The kernel identifies the managed timed image at spawn. ClockPeer checks
the active Account session, its original login participant and issuer, and
the live synchronous call from the client to UAC. At timed it also checks
the live UAC to timed call. The call itself carries the single operation
and value; no reusable grant is issued. The kernel owns peer provenance
because userspace cannot inspect pending call generations or session rows.

UAC chooses the review and verifies the credential. A registered session
may change automatic synchronization. Manual UTC changes require an
administrator credential, including reauthentication by an administrator.
The console and SSH prompt use foreground byte input. Other callers fail
closed pending support for clock requests in the protected Display queue.
Only timed persists the schedule and steps UTC. Timezone selection is
independent. Explicit synchronization does not enable scheduling.

The managed timed image is the only source of OPEN_TIMED. VFS checks
the exact /state/timed.cfg path on the trusted state mount before opening
and again during resolution. The one-byte value is written in place and
synced before the running scheduler changes. This does not grant storage
administration or access to another service's state.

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

## Protected editor save

Note's save_to_file_atomic may fall back to a direct write. The opt-in
VFS consent fixture covers a single lowercase leaf and at most eight bytes
on its own protected tmpfs. It cannot authorize Note's save. A supported
commit must consume one grant for an immutable staged payload, pinned
parent, exact leaf, mount and expected destination identity/version in
the same VFS transaction. Reject symlink redirects, changed targets and
Save As without a fresh review. Do not fall back to direct write.
