# Yindle 0.1.3 source map

Read each row with [the exact package adjacency list](graph.tsv) and
[registry versions, licenses and build scripts](dependencies.tsv). The
first column of the graph is the source directory. Inspect src/lib.rs for
libraries, src/main.rs for binaries and the submodules below. Backend
names below omit cups-backend-. Class describes reuse in printd, independent
of build status. Unlisted direct resource requirements were not identified
on the described path. Requirements propagate along graph edges.

No member build.rs or required C++ scheduler library found. The Rust libc
crate supplies declarations, not the host ABI. Any path through yindle-sys
needs the relevant native calls behind its Unix gates. NSS and PAM load
system libraries at runtime. TLS edges bring rustls and AWS-LC native
code with a C/assembly build toolchain (cc and target-specific build
configuration). A lockfile ring entry alone doesn't show use. No libdbus,
Avahi, libcups or libusb link is needed for Yindle's respective direct
wire or device implementations. CUPS filter programs are separate runtime
dependencies. Backend rows all inherit the Unix child contract, sanitized
argv/environment, job file or stdin, stderr status and exit codes of
backend-common. They have no independent authenticated job owner.

| Component | Class | Observed responsibility and reason |
|---|---|---|
| ipp-codec | Direct | codec.rs, tags.rs, model.rs parse slices and emit Vec, preserve group order, private codes and document offset. Native build and link. No IO, policy or user verification. |
| mime-db | Small adapter | lib.rs and regex.rs classify and cost filter paths. Native library builds. load_dirs reads directories, canonicalizes and opens types/convs. Use only bounded trusted rules, no automatic program selection. |
| httpd | Blocked | request, headers and server handle HTTP/1 framing, Host checks, timeouts, Tokio IO and body storage. Native errors on random and zeroization. Requalify temporary files, cancellation, limits and transport before accepting secrets. |
| job | Substantial | RequestRoot d-files and IPP c-files plus job.cache. Writes assume exclusive no-follow 0600, sync and rename. Extract transitions, replace path persistence, wall clock and string owner with authorized durable records. |
| printer | Substantial | printers.conf/classes.conf load/save, defaults, ids, device URIs and allow/deny ACLs. Reuse validation ideas, protect credentials separately, reject mixed ACLs. No transport authority follows from configuration. |
| ops | Substantial | dispatch, async_exec, security and gzip couple IPP routing, admin paths, ACLs, compression, spool, discovery and job execution. Map a tested subset to typed calls only after authorization. |
| authn | Replace | HTTP Basic, PAM canonical account, shadow/crypt fallback and injected token verifier rely on NSS, system credential files and secrets. Never collect local passwords. |
| authz | Replace | Location/Limit/Policy uses host masks, subjects and system groups. Retain deny/privacy tests, use native caller authority. |
| cups-config | Blocked | lexer and config parse daemon/files settings including users, paths and executable environment. acl.rs:607–608 needs LocalInterface and matches_with_interfaces. No permissive @LOCAL replacement. |
| events | Small adapter for ring only | Bounded sequence queues, waiters and leases useful. Separate subscriptions.conf secure IO and ownership checks. Reauthorize reads and expire slow consumers. |
| dnssd | Defer | mdns-sd advertises and browses across interfaces with a printer registry and background processing. Needs multicast UDP, service policy and untrusted record handling. |
| cups-tls | Substantial | x509.rs and lib.rs handle cert/key files, creation, trust, reload and Tokio server TLS. Requires protected keys, entropy, accurate time and provider port. Client TLS service cannot terminate listeners. |
| cups-dbus | Replace | Background worker implements Unix bus wire signals via /run/dbus/system_bus_socket. Use session-scoped IPC with redaction. |
| cups-log | Replace | Access, error, page and audit logs, time formatting, protected files/syslog. Avoid URL, user and title leakage. Use explicit events. |
| backend-common | Unsuitable whole | CUPS process convention, device URI and discovery escaping, descriptors and device validation. Translate pure validators only. |
| pipeline | Unsuitable | security, channels, sandbox, exit and PPD rules resolve executable chains, pin trusted paths, clear environment, pipe stages, read fd 3/4, apply limits and terminate process groups. No equivalent native containment proved. |
| yindle-sys | Blocked | fs, net, nss, pam and sandbox concentrate unsafe libc IO, locks, Unix credentials, dlopen libpam.so.0/crypt, uid/gid, rlimits, no-new-privs, Landlock, seccomp and executable pinning. Building a cfg-reduced crate omits required APIs. |
| cupsd | Unsuitable whole | lifecycle, server, cgi and logging combine listeners, Unix peers, TLS, signals, persistent state, privileged configuration, helpers and policy. Would duplicate service owners. |
| cups-exec | Unsuitable | plan.rs and main validate launcher flags, identity, sandbox and exec target. Native worker supervisor must enforce equivalent isolation before execution. |
| cupsfilter | Defer | cli and main load MIME/PPD and run external conversion pipes under pipeline controls. No need for PDF copy. |
| cups-deviced | Unsuitable | Enumerates and runs installed backend executables, collects discovery output under time limits. Prefer controlled providers. |
| cups-driverd | Defer | Scans trusted paths and processes PPD, compressed PPD and drv metadata. Large legacy parsing surface. |
| cups-lpd | Unsuitable | RFC1179 input, control/data handling and local IPP forwarding add a legacy trust boundary. |
| ipp | Substantial | Streams files to remote HTTP(S), polls jobs and bounds chunked replies. Reuse state machine ideas. Replace URI credentials, native trust roots, std sockets and process status. |
| file | Replace | FileDevice and patterns guard file URI paths via config and parent checks. A path allowlist cannot represent a user's exact publication grant. |
| socket | Defer | JetDirect TCP 9100, raw bytes and bidirectional status. No authenticated IPPS semantics. |
| lpd | Defer | RFC1179 remote TCP acknowledgements, file length/control framing and libc sockets. No authenticated ownership. |
| snmp | Unsuitable | UDP SNMPv1 community discovery is unnecessary and untrusted. |
| dnssd backend | Defer | Browse and resolve printer service names, then forward to a backend. Preserve scheme and resolved-address checks, forbid implicit enrollment. |
| usb | Blocked | Resolves IEEE-1284 IDs and /dev/usb/lp* or /dev/usblp* character devices with no-follow and fstat. No qualified class lease. |
| parallel | Defer | IEEE-1284 local device node writes require trusted device access. Unrelated to emulated DOS ports. |
| serial | Defer | RS-232 device selection, termios and line settings need an authorized serial owner. |

The full daemon also uses Tokio, tracing and TLS as shown in the graph.
The release profile requests unwind. Native probe binaries use panic abort.
Do not rely on unwinding to recover document workers. The relevant
upstream contracts are in [pipeline](https://github.com/vindeckyy/yindle/blob/2f952d4d6b38fcd271a2c3bd413bc96ee4230820/crates/pipeline/src/lib.rs),
[sys](https://github.com/vindeckyy/yindle/tree/2f952d4d6b38fcd271a2c3bd413bc96ee4230820/crates/sys/src)
and [backends](https://github.com/vindeckyy/yindle/tree/2f952d4d6b38fcd271a2c3bd413bc96ee4230820/bins/backends).
