# SUNPRINT-00 · Printing architecture and portability

**PASS for the feasibility audit, 2026-12-30.** Proceed with **Option B**,
a native Ring 3 owner using Yindle's bounded IPP codec behind a small
adapter. Qualify the codec and authenticated local volatile queue first.
Persistent submission is **BLOCKED** by service identity, storage and
publication guarantees. Guest execution is **NOT_RUN**. This decision
authorizes no installation, listener, package release or driver.

[Gate ledger](SUNPRINT-00-results.json) · [Replay and evidence](sunprint-00-evidence/README.md) ·
[32 component assessments](sunprint-00-evidence/components.md) ·
[Directed dependency graph](sunprint-00-evidence/graph.tsv) ·
[Dependency licenses](sunprint-00-evidence/dependencies.tsv)

## Decision and cost

| Path | Benefit | Cost and disposition |
|---|---|---|
| A · full Yindle | Closest scheduler operation, policy, config, subscription, spool and filter contracts for existing CUPS clients | Maintain a platform fork for Unix APIs, users, descriptor inheritance, process groups, trusted executable loading, security controls, TLS, discovery, signals and lifecycle. Still needs client tools, libcups and converters. Reject for native service. |
| B · selective | Dependency-free wire layer with explicit decode budgets, CUPS tags and byte-preserving groups. MIME rules can follow on demand. | Own the small queue, policy, recovery and transport. Track codec upstream and differential vectors. Borrow semantics and tests from jobs, printers and ops. Do not fork their persistence, config ACLs or dispatcher by default. |
| C · native plus ipp.rs | Viable second codec and independent interoperability oracle. Optional async and synchronous clients could save HTTP work elsewhere. | Even minimal mode brings enum derives, numeric traits, bytes, http and thiserror. Still need queue, CUPS extensions, admission, budgets and native transport. Default reqwest client and the separate printer framework add more porting than the initial protocol needs. Reconsider if Yindle maintenance or wire fidelity fails. |

Keep internal operations typed. IPP belongs at an adapter, including
an offline fixture in 01. There is no reason to serialize every local
command through HTTP. Driverless outbound IPPS comes before any sharing.
Use a separately installed, explicitly authorized inbound gateway only
when required. Neither desktop nor server starts a print listener by default.

## Provenance and supply chain

Versions below come from the inspected trees. Dates identify the latest
commit seen in each shallow clone, evidence of recent activity, without
a support guarantee. No vendor files or dependencies were added to the
product. Paths in the component inventory are relative to the pins.

| Project and source | Package, edition, MSRV | Rights, maintenance and tests |
|---|---|---|
| [vindeckyy/yindle](https://github.com/vindeckyy/yindle/tree/2f952d4d6b38fcd271a2c3bd413bc96ee4230820) · Dec 24 | 0.1.3, 2021, 1.88 | LICENSE-MIT and LICENSE-APACHE, NOTICE. Dependency updates, workspace unit/integration/doc tests and fuzz directory. [Project guide](https://vindeckyy.github.io/yindle/) is secondary to manifests and code. |
| [ancwrd1/ipp.rs](https://github.com/ancwrd1/ipp.rs/tree/981d7a047af13d16489a7c2c47660a3fcc029712) · Dec 29 | ipp 9.0.0 unreleased, 8.0.0 last release in changelog, 2024, no declared MSRV (edition floor 1.85) | MIT/Apache-2.0 choice in manifest and README, linked texts, no standalone root license files found. Parser unit tests, latest release security policy. Confirm notices before redistribution. |
| [heeen/ipp-printer-app](https://github.com/heeen/ipp-printer-app/tree/44f482af42401e9e79b9de516bb461e1ce65628a) · Oct 27 | 0.10.0, 2021, 1.74 declared, transitive floor untested | LICENSE-MIT, Florian Hänel 2026. Interface selection updates, golden_ipp and discovery tests. [API](https://docs.rs/ipp-printer-app/0.10.0/ipp_printer_app/) and src/server.rs expose a device framework, not a local authority. |
| [OpenPrinting/cups](https://github.com/OpenPrinting/cups/tree/4c9379559d3db3544b2caff1e6f99c5187b14881) · Dec 24 | configure.ac 2.5b1 development, C/C++, Rust fields N/A | Apache-2.0 LICENSE with specific header and GPLv2 exceptions in NOTICE. Preserve OpenPrinting, Apple, ESP and third-party attributions including MD5/Kerberos. Active CI, test/4.* IPP and 5.* CLI cases. SECURITY.md covers production releases. |
| [typst/pdf-writer](https://github.com/typst/pdf-writer/tree/7177ebad8df558272cbd2c621012b7fe608ca415) · Dec 14 | 0.16.0, 2021, 1.88.0 | LICENSE-MIT or LICENSE-APACHE. Content, structure and renumber tests. Low-level writer with caller-owned correctness and memory limits. |

**Licensing decision.** Root README still says MIT / Apache-2.0 to be
determined. No root LICENSE was found. The permissive options appear
suitable for evaluation. This is a **PARTIAL** distribution review.
Yindle's [NOTICE](https://github.com/vindeckyy/yindle/blob/2f952d4d6b38fcd271a2c3bd413bc96ee4230820/NOTICE)
assigns original Rust code to Apache-2.0 OR MIT, copyright 2026 Yindle
Contributors. Both data/mime and crates/mime-db/tests/fixtures copies
of mime.types and mime.convs are Apache-2.0 only. Retain all notices,
license texts, change records and provenance. Avoid shipping those
datasets until needed. Check final features, static linkage, fonts,
provider sources and bundle assets under [SunApp policy](../packages/SUNAPP-FIRST-DISTRIBUTION.md)
before release. No blanket license approval follows from repository defaults.

The TSV lists 120 Yindle, 200 ipp.rs, 140 app and 25 PDF registry package
records including dev and target dependencies. These are resolution sizes,
not shipped code or RSS. Review compound AND terms (including Unicode,
ISC and BSD), CDLA data and native providers independently. The selected
codec and MIME crate have zero dependencies. CUPS INSTALL.md requires
a POSIX build environment and make, with optional zlib, Avahi, libusb,
TLS providers and PAM. [Host package declarations](sunprint-00-evidence/host-packages.txt)
show Zlib, LGPL families, mixed GPL/LGPL, Apache-2.0 and custom terms.
They describe this host only. No CUPS configure or linkage was attempted.
LibreSSL and alternate platform closure remain unresolved.

**Security review.** Locked RustSec scans at the database revision in
the ledger returned zero vulnerability matches across all four Rust
resolutions. Yindle had yanked serde, serde_core and serde_derive
1.0.229 warnings. Re-resolve and review before any wider import. These
scans cannot clear source logic, native providers or missing disclosures.

* Yindle SECURITY.md and CHANGELOG.md describe private reporting, credential
  handling, admin path checks, privacy defaults, executable verification
  and environment filtering. Optional client certificates do not establish
  a scheduler user, and automatic revocation checking cannot be assumed.
  Preserve these distinctions. No complete public advisory history verified.
* ipp.rs CHANGELOG.md records a malformed-length panic correction in 7
  and collection-depth protection in unreleased 9 (parser.rs limit 32).
  The app resolves ipp 6.0.1, so do not assume either fix. Its axum
  server buffers and copies Bytes, derives job user data from the request,
  enables mDNS by default and stores printer JSON separately from its
  in-memory jobs. Use DeviceBackend and RasterDriver as design references.
  No independent app or writer security assurance was established.
* Treat [CUPS GHSA-6qxf-7jx6-86fh](https://github.com/OpenPrinting/cups/security/advisories/GHSA-6qxf-7jx6-86fh)
  concerning job option handling as a regression category. No claim about
  affectedness of this development snapshot. Never expand untrusted IPP
  attributes into executable arguments.

## Measurements

Linux x86_64, rustc 1.98.0-nightly (8954863c8), explicit GNU host target.
Native uses tools/build_native_std.sh, x86_64-sunlightos.json, built
std and panic_abort with services/user-space.ld. The kernel target is
different. The working tree was active during inspection, including
Chronos, libc and version changes. The ledger records observed revisions
and local package versions. This was not a frozen clean-tree qualification.

| Probe | Hosted tests including doctests | Native release |
|---|---|---|
| [ipp-codec](sunprint-00-evidence/ipp-codec.txt) | PASS 38 + 1 | PASS library and fixture link |
| [mime-db](sunprint-00-evidence/mime-db.txt) | PASS 5 + 13 + 5 | PASS library only |
| [cups-config](sunprint-00-evidence/cups-config.txt) | PASS 27 + 27 + 6 + 1 | FAIL Unix interface ACL types and method absent |
| [httpd](sunprint-00-evidence/httpd.txt) | PASS 18 | FAIL stock Mio and separate patched control |
| [Fixture](sunprint-00-evidence/main.rs) | PASS [113-byte request and response bytes](sunprint-00-evidence/fixture.txt) | PASS static ELF link, execution NOT_RUN |
| ipp.rs without defaults and pdf-writer | NOT_RUN | PASS libraries only |

The hand-encoded [RFC 8010](https://www.rfc-editor.org/rfc/rfc8010.html)
vector checks IPP 2.0 Get-Printer-Attributes, request 7, utf-8, en and
printer URI, exact wire equality, missing end marker rejection, parsed
structure, document offset and deterministic successful printer-name reply.
It is an offline smoke test, without independent printer conformance.
No native link errors occurred for the fixture. The other failures are
compile errors before linkage. [Diagnostic excerpts](sunprint-00-evidence/native.txt)
show stock Mio 1.2.5 lacking IoSourceState, tcp and Selector. A separate
resolution compiled vendored Tokio 1.55.0, Mio 1.2.6 and socket2 0.6.7,
then failed in httpd headers.rs:12 and server.rs:1474 on Unix-gated
zeroize helpers and fill_random. Native Tokio alone is insufficient.
Do not fake entropy, leave secrets uncleared or make missing ACLs succeed.

All upstream work stayed in scratch and standard dependency caches.
No host printing changes, server, discovery, jobs, deployment, VM access
or production registration. No dedicated SUNPRINT guest was identified
for this work. Running guest identity, generation, storage and payload
are unavailable. No claim about the protected guest follows from linking.

## Native compatibility matrix

Source locations are repository-relative. Prior gates below apply to
their specific builds only. See [ownership](ownership-boundaries.md),
[servicing](sunlight-system-servicing.md) and [State policy](sunlight-state-policy-01.md).

| Requirement | Evidence and usable subset | Printing gap |
|---|---|---|
| POSIX, libc and Rust | sunlight-libc/src/lib.rs, tools/native-std and [native std](../native-std-foundation.md) provide Rust std overlay, files, timers and native wrappers. [Python PY7](../runtime/python-py7-filesystem-lifetime-posix-links.md) documents revocation on replacement. | PARTIAL. No general cfg(unix), raw Unix fd, POSIX open-unlink or retained directory-relative contract. Never set cfg(unix) to bypass gates. |
| Tokio TCP | [SSH-1E](sunlight-ssh-1e.md), [1F](sunlight-ssh-1f.md) exercised native TCP, readiness and settlement. [OWL-ASYNC](../wiseowl/OWL-ASYNC-01.md) separates hosted multithread/Unix peers from native owner task. tools/vendor/mio-1.2.6/src/sys/sunlight_tcp.rs uses nonblocking IPv4 NativeSocket, socket2 sys/sunlightos.rs has unsupported paths. libc net_bridge tracks generations, services/net_server/src/main.rs dispatch owns sockets. | PARTIAL. Use current-thread and bounded tasks. Test partial IO, cancellation, timeout, DNS and reconnect. No Tokio UDP export or general IPv6 guarantee. |
| HTTP | sunlight-http/src/lib.rs serializes requests and parses response headers, sunlight-fetch owns client transfers. | PARTIAL. Qualify binary POST streaming, strict lengths/chunks and capped response bodies. No qualified native IPP server. Yindle httpd build FAIL. |
| TLS | sunlight-tls/src/main.rs TLS IPC, rustls WebPKI roots, certificate snapshots, client configuration with no client auth. | PARTIAL. Qualify printer names, chain, time, private roots, revocation policy and session isolation. No assumed server keys, mTLS principal or automatic self-signed acceptance. |
| DNS and DNS-SD | services/sunlight-resolved owns upstream configuration. net_server refreshes resolver state. | BLOCKED for discovery. Unicast lookup does not qualify link-scoped UDP joins, TTL, interface policy, SRV/TXT, record expiry or advertising. |
| Unix peers, PAM/NSS, groups | ipc/src/account_session.rs SessionRef id/epoch, services/sunlight-sessiond sync_account_session_authority, sunlight-uac/src/accounts.rs snapshots and bin/uac_service.rs password/session flow. Kernel syscall.rs ValidateSessionCaller and pending call attestation have role constraints. | BLOCKED for printd until peer facts tied to the pending request, account lifetime, image and session are available to this service. No generic NSS emulation. Add explicit headless service principal policy. |
| Administration and confinement | UAC delegation.rs, capability.rs and kernel capability enforcement, VFS owner checks. | BLOCKED for filters. No print-specific grant or evidence of equivalent Landlock, seccomp, setresuid, rlimits, verified exec and network isolation. Deny unsupported requests. |
| IPC and bulk | ipc/src/lib.rs request/reply, notifications, ipc/src/fastlane_authority.rs handles and session checks. | PARTIAL. Start with bounded copied chunks. No FastLane admission until grants, transfer bounds, producer death, revocation, tamper resistance and teardown are tested for print. |
| systemd and activation | services/sunlightd/src/{unit,dependency,supervisor,activation,recovery}.rs model storage rights, dependencies, readiness generations, stop and restart. [03B](sunlight-service-manager-03b.md) is a scoped pilot. | PARTIAL. Add a reviewed unit only in implementation. Require single writer, restart fencing and client reconnect. No systemd socket or privilege emulation. |
| Spawning, pipes and cleanup | sunlight-libc/src/lib.rs spawn_with_stdio_env, pipe, dup2, waitpid and kill. c_file.rs fcntl accepts selected dup and flag operations. [TerminalView](SUNTERM-02A.md) shows bounded broker FIFOs, wakeups and foreground cancellation. | PARTIAL. PTY readiness does not establish pipeline fd 3/4, process-group kill, leak-free inheritance, job reaping or advisory locks. No proven flock or record lock for spool. |
| State and Home | sunlight-fs/src/policy.rs service_decision binds state paths to owners. Ring 3 VFS owns namespace. [State SDK](sunlight-state-policy-01-sdk.md) host atomic objects and limits. sunlight-state-storage/src/main.rs native _start logs disabled and exits 1. | BLOCKED. Require service-owned persistent SUNSTATE or qualified equivalent. Verify actual Home mount and writable destination separately. No ordinary /tmp, boot RAMFS, shared FAT or arbitrary SM bypass. |
| Publication and locking | libc file_finish, file_sync, dir_sync, rename_no_replace and guarded_file_mutation. kernel/src/arch/x86_64/syscall.rs checks retained FD authority for syscall 201. sys_dir_sync 154 returns EIO on ordinary valid path fallback, vfs_c2e_candidate can route to service. [Persistence evidence](sunlight-storage-persistence-02.md). | BLOCKED pending actual mounted backend barriers, exclusive creation, no-follow, vacant-target atomicity and crash tests. ipc/src/vfs_grants.rs read/execute grants cannot authorize saving. vfs_consent.rs explicitly development-only. |
| D-Bus and logs | ipc/src/lib.rs show_notification_from, recent KV and DND, debug_log. sunlightd/src/journal.rs setup_pipe returns None and drain_pipe returns zero. | PARTIAL. Send redacted owner events to session UI, allow headless polling. Do not rely on stdout capture for durable audit. |
| USB | kernel/src/usb_xhci.rs bulk path selects storage class 08, usb_direct_grant.rs binds BAR/DMA owner. services/sunlight-usb-mouse is HID. | BLOCKED. No printer class 07 interface, status, exclusive lease, disconnect fencing or /dev/usblp contract identified. |
| UI and documents | sunlight-ui/widgets/document_canvas.rs provides page layout, drawing and hit tests. [Document Viewer](../document-viewer.md) reports native Hayro page count and BGRA rendering, superseding older compilation gap notes. | PARTIAL. Preview candidates only. Native text extraction unsupported there. Generation, print layout and isolated validation need separate gates. |
| Bundles | sunlight-libc/src/sun_exec.rs resolves manifests and launches native, Helios and Chronos bundles, UAC handles installation. | PARTIAL. An app launch carries no right to replace a service or install privileged workers. |

[Qalculate audit](../audit/helios-qalculate.md) documents historical VFS
gates. [Qt-48](../apps/helios-qt-interactive-qualification.md) supplies
interactive TCG replay techniques, not PrintSupport evidence. Follow
[Pulse-01A](../apps/HELIOS-PULSE-01A.md) for a narrow compatibility
gateway terminating at a native owner. Its [delegation gap](../apps/HELIOS-PULSE-02.md)
is decisive here. An authenticated gateway is still a different principal
from the individual submitting client.

## Proposed service and trust boundaries

```text
native apps / CLI / Control Panel / future Qt and Chronos adapters
                   | shared SDK, authenticated local IPC
optional IPPS gateway -- delegated requests --> printd (Ring 3)
                       | registry, scheduler, quotas, policy, events
                       + private State spool and recovery journal
                       + publication broker --> authorized Home object
                       + scoped IPPS worker --> configured printer
                       + future USB worker --> device service lease
```

sunlightd supervises printd independently of sessiond and Display.
The kernel retains existing caller, memory, process and device enforcement.
Printing policy, parsing, scheduling and conversion stay in Ring 3.
Only extend a protected mechanism when an identified owner cannot attest
a caller or confine a worker. No kernel fallback.

* **API.** Negotiate version and limits. Enumerate permitted queues and
  capabilities, Begin with destination ID, format, options, declared
  length and idempotency key, Write with sequence and offset, Commit,
  Abort, Get, ListMine, Cancel and Watch with a sequence cursor. Return
  typed denied, unsupported, quota, busy, stale and outcome-unknown errors.
  Separate printer CRUD, queue pause/resume, test print, global defaults
  and sharing permissions. A personal default never expands access.
* **Identity.** Bind every call and upload token to attested account
  incarnation, session epoch, sender image/process lifetime and service
  generation. Use stable non-recycled owner IDs for history. Recheck on
  reads, cancel, subscriptions and publication. Deny absent or stale proof,
  hide foreign IDs and redact metadata. Session end revokes upload and
  export rights. Hold committed jobs needing fresh consent. Server automation
  requires individually provisioned role and queue grants. UAC approval
  binds action, target, requester, expiry and nonce. Never trust a PID,
  display name, IPP requesting-user-name or identity in a document.
* **Flow and limits.** Proposed initial test budgets are 16 KiB control,
  64 KiB metadata, 4 KiB copied chunks subject to IPC capacity, one active
  upload per principal, 8 MiB per PDF, 4 jobs/32 MiB per user and 128 MiB
  global with free-space reserve. Reject before allocation, charge actual
  bytes and outstanding reservations, use checked arithmetic, idle and total
  deadlines, bounded event queues and fair per-owner rotation. Tune using
  native peak RSS, latency and storage measurements. Pause on pressure.
* **Parsing.** Frame before decode, split attributes from document bytes
  using validated offset. codec.rs defaults include depth 10, 256 groups,
  4096 attributes, 8192 values and 1 MiB aggregate value bytes. Lower via
  decode_with_limits and outer caps. Validate operation, version, request
  ID, group order, singleton cardinality, tags, lengths, strings, options
  and exact body consumption separately. Reject URI submission, compression,
  ambiguous HTTP framing, extra documents and unsupported commands. Apply
  equivalent limits to replies and isolate expensive PDF parsing.
* **Recovery.** Receiving → validated → queued → processing → completed,
  held, canceled or failed. Stage immutable content under opaque IDs with
  private ACLs. Verify length and digest. Persist content before committing
  a revisioned manifest and idempotency mapping. Require backend-confirmed
  namespace durability before acknowledging persistent acceptance. Fence
  writers by service epoch. On restart reconcile records, sizes and digests,
  quarantine inconsistent entries, reclaim orphan reservations and stage files,
  and resume only safe queued work. Reconcile interrupted exports by receipt.
  Hold uncertain remote/physical completion for operator review to prevent
  duplicate sheets. Cancellation after dispatch may be too late.
* **Privacy.** Delete payloads on terminal transition, abandon incomplete
  uploads on disconnect or timeout, expire held data after a proposed 24 h
  and retain minimal owner-visible status for 24 h. Retry failed cleanup,
  charge remaining bytes and alert. No secure-erase promise. Require protected
  storage and review encryption against offline disk access before sensitive
  deployments. Audit subject ID, action, opaque IDs, counters, result and
  timestamp with bounded rotation and restricted reads. Exclude content,
  filenames, titles, URIs, tokens and credentials from logs and recent KV.
* **Workers.** Approved immutable binaries only, one job-scoped read lease
  and one output channel or device grant. No ambient Home, general network,
  inherited descriptors, executable environment, raw DMA or shell. Budget
  CPU, memory, pages, expansion, children and time. Kill, reap and revoke
  on timeout or crash. Block conversions if confinement cannot be enforced.
* **Network.** Configure each destination through admin policy. Restrict
  scheme, port, subnet, resource and resolved addresses at connection time.
  Allow local networks only by explicit scope. Reject userinfo, redirects,
  rebinding, metadata endpoints and unexpected loopback/link-local targets.
  Verify TLS name, trust and time without downgrade. Check response IDs,
  status and media limits. Treat discovery as rate-limited suggestions,
  never credentials, automatic installation or configuration. Sharing
  additionally requires explicit interface/firewall policy, server keys,
  authenticated principals mapped to scoped delegations, replay protection,
  throttling and revocation. No anonymous or implicit loopback authority.

## Sunlight PDF Printer

**Stage A · passthrough.** Accept one existing application/pdf stream
with an exact destination authorization. Use a known, small, unencrypted
fixture first. A bounded isolated reader must verify structure, page tree,
resource limits and permitted features. Header sniffing alone is insufficient.
Reject unsupported encryption, external references, attachments, active
actions and transformations. Validation does not sanitize bytes. Offer
only settings that can be honored without editing. Preserve original bytes
and verify the published length and digest. Preview is optional.

A save broker or authorized client retains a destination directory and a
single vacant leaf, scoped to owner, job, mount generation and expiry.
Create an exclusive private sibling on that same volume, copy the immutable
spool stream, finish, sync, revalidate consent, publish without replacement
and sync the directory. Record a receipt before declaring completion.
Never rename across State and Home, accept a caller path at printd, expose
a partial file or clobber an existing document. On conflict, changed mount,
logout or expired consent hold for fresh authorization. On failure after
rename reconcile the exact object before retry. Test cleanup of both
volumes separately. Headless output needs an equivalent preauthorized
single-object grant.

**Stage B · text.** Evaluate [pdf-writer](https://docs.rs/pdf-writer/latest/pdf_writer/)
with four normal dependencies (bitflags, itoa, memchr, ryu). It buffers
the document and exposes objects/content streams. Supply pagination,
metrics, font embedding rights, glyph coverage, shaping, Unicode mapping
and page limits. Start with fixed margins, wrapping, tabs, CR/LF and
form feed. Reject invalid UTF-8, decode CP437 explicitly and report missing
glyphs. Test extracted text with an independent reader and native rendered
pages. Host or native library compilation says nothing about output fidelity.

**Stage C · rendering.** Freeze document model and layout into physical
page units with margins, font metrics and deterministic page breaks.
Render rich text from that model, not screen pixels. Send PDF only when
advertised. Otherwise qualify bounded page bands, DPI, media, duplex,
color and PWG Raster serialization. Hayro raster output alone is insufficient.
Yindle data/mime/mime.convs references external pstops, pdftopdf,
pdftoraster and rastertopwg. pipeline resolves filters from MIME and
PPD cupsFilter entries. cupsfilter orchestrates executables. Neither
provides a self-contained converter. Ghostscript and MuPDF are disabled
legacy paths in the viewer. Keep PostScript, cups-filters and vendor
drivers outside the base pending independent source, licensing, sandbox
and output reviews. Prefer driverless PDF/PWG over legacy PPD chains.

## Clients and deployment

OpenPrinting systemv/lp.c uses cupsGetNamedDest, cupsPrintFiles or
cupsCreateJob and cupsStartDocument. cups/dest.c uses cupsDoRequest,
cups/request.c handles transport and scheduler/ipp.c owns operations.
Thus wire IPP, CUPS-private operations and job semantics, client C API,
dynamic ABI, configuration files, CLI behavior, print dialogs and filters
each need independent qualification. No local cups socket, printers.conf,
client.conf, lpoptions, PPD compatibility or libcups symbols are promised.

| Consumer | Integration target |
|---|---|
| Native reader, browser, Writer and office | Freeze authorized document or paginated snapshot, invoke shared dialog and SDK. Browser requires user action and document lifetime binding. Prevent silent background submissions and fetching arbitrary resources. |
| Qt applications | First prefer a PrintSupport platform plugin rendering PDF to SDK. Audit actual plugin dependencies. [Qt CUPS device code](https://codebrowser.dev/qt6/qtbase/src/plugins/printsupport/cups/qppdprintdevice.cpp.html) illustrates destination and PPD assumptions. Test a genuine Qt job independently of Qalculate startup. |
| GTK and Linux office/browser binaries | Identify loaded backend or portal per build. [Historical GTK CUPS backend](https://sources.debian.org/src/gtk%2B2.0/2.24.32-3/modules/printbackends/cups/gtkprintbackendcups.c) illustrates library integration. Prefer a scoped portal or native adapter when possible. |
| lp, lpr, lpstat, cancel | New SDK tools can offer a documented subset. Unmodified binaries need compatible ELF loader, SONAME, symbols, data layout, defaults, errors, option behavior, local transport and scheduler responses. |

Inventory real imports and trace requests before choosing a selective
libcups client port versus a limited shim. A real port improves fidelity
but imports Unix configuration, HTTP, TLS and discovery. A shim must
document unsupported symbols and cannot invent success. Either requires
attested per-user delegation and differential tests. Do not bind a public
port to satisfy desktop binaries.

**UI contract.** Following the [HIG](../design/sunlight-human-interface-guidelines.md),
PrintDialog coordinates PrinterSelector, PageSetup, capability-dependent
options, preview and explicit submit. PrintPreview uses bounded cached
page renders and DocumentCanvas, invalidates stale requests and releases
leases on close. PrintJobList and PrinterStatusView use filtered snapshots
and events with resync. Keep normal print separate from Control Panel
discovery, authorized add/remove, personal and system defaults, capabilities,
job and queue pause/resume, cancel and test page. Disable unavailable
features with reasons. Support keyboard navigation, focus restoration,
themes, low resolution and both Display-managed and client decorations.
Closing a dialog aborts drafts only. No UI dependency for CLI or server.

**Packaging.** Keep only stable shared SDK contracts and existing IPC in
the lightweight runtime as justified. Offer one supervised first-party
service through the [system feature lifecycle](sunlight-system-update-roadmap.md)
with independent State migration and rollback. No per-app scheduler.
Expose a small versioned SDK with async progress, errors and cancellation,
headers, fixtures and examples. Package optional desktop helpers, third-party
ports, converters and printer-specific applications as independent signed
SunApps with exact recipes, metadata, notices, review and qualification
before publishing. A bundle never acquires an automatic service role.
Trusted service adapters and privileged feature changes follow servicing
policy. Pin backend ABI, authenticate worker images and rollback separately.
Load workers and preview on demand, limit simultaneous jobs, keep server
GUI-free and measure idle wakeups, peak memory, queue latency and cleanup.

## Chronos boundary

In chronos-core/src/dos.rs dispatch admits keyboard INT 16h but lacks
a BIOS INT 17h host service. dispatch_dos jumps from AH=02 to 06
without AH=05 printer output. fs.rs recognizes PRN as a device spelling.
No functional LPT1 sink or 378h/278h/3BCh printer registers were identified
in io.rs. text_mode.rs display_char maps ASCII and selected line drawing
with a middle-dot fallback. dos.rs case tables are not a full decoder.

Route BIOS initialize, status and byte output, DOS AH=05, PRN/LPT1 handle
writes and optional emulated data/status/control strobe edges into one
bounded virtual device. Model paper, selected, busy, ACK, timeout and
error transitions with correct polarity per interface. Never forward port
IO. Associate a bridge with one authorized host session and selected queue.
Deduplicate strobe writes, track duplicated handles, flush on last close
or explicit finish, offer a bounded idle prompt for BIOS streams and discard
unconfirmed data on abnormal exit. Form feed advances a page within a job.
Decode CP437 and CR/LF explicitly, preserve page boundaries and reject
unknown ESC/P, PCL, binary and PostScript streams. Report buffering separately
from completion. No guest paths, credentials, devices or raw backend access.

## Implementation and qualification roadmap

All milestones require a dedicated authorized development installation.
Before deployment verify identity, guest UUID, generation, stopped disk
health, free space and recoverable baseline. Use the established dev.sh
workflow with explicit private SUNLIGHT_VM_DIR, no disk duplication.
Record source, expected/installed/running hashes, generation, SSH and
boot verification. Use interactive SSH and existing QMP as appropriate,
check process and resource settlement, and retain rollback evidence.
Stop on identity drift. Test headless and desktop service behavior separately.
Each exit below requires native evidence, including denials.

| Milestone and objective | Dependencies and implementation | Security gate | Native exercise and required outcome | Excluded |
|---|---|---|---|---|
| SUNPRINT-01 · local foundation | Pin codec, preserve notices, establish authorized service role, SDK schema, sunlightd test unit, in-memory fixture queue and virtual sink. | Validate pending caller, account epoch and owner on every operation. Bound decode and copied uploads. | Run exact fixture ELF, compare reply bytes, reject truncation and excess limits. Two users submit, list, cancel and replay stale tokens across restart. Require isolation, explicit volatile loss, bounded memory, no listener and clean shutdown. | Persistence, real PDF, HTTP, UI and filters. |
| SUNPRINT-02A · durability prerequisite | 01 plus service identity, VFS and State owners. Provision private storage, writer fencing, reservations, journal, retained Home grant and receipt API. | Quotas, mount identity, non-replacement, sync guarantees and revocation. | Crash at each commit boundary, restart and cold boot, inject full media, competing writers, target swaps and lost grants. Every acknowledged record survives once, no partial final output, no foreign access, or gate stays closed. | Document conversion or printing claims. |
| SUNPRINT-02B · PDF passthrough | 02A, confined validator, Sunlight PDF Printer, CLI, single-job publication and cleanup. | Reject malformed, active, oversized and unauthorized input. No arbitrary path operations. | Print known PDFs on desktop and headless grants, cancel before and after commit, interrupt publication. Require identical hashes, correct receipts, collision denial and zero orphan bytes after reconciliation. | Text generation, raster, physical output. |
| SUNPRINT-02C · text generation | 02B, audited writer, licensed fonts and complete CP437 mapping. | Isolated renderer, page and allocation budgets. | Compare UTF-8, CP437, tabs, long lines and FF against golden text and page images. Require correct pagination, glyphs and bounded failures. | Rich text, PCL and PostScript. |
| SUNPRINT-03 · management | 02B, Control Panel and UAC. Registry, defaults, capabilities, queue controls, own jobs and fixture test page. Reserve discovery for 05. | Separate personal actions from privileged mutations. Recheck stale approvals. | Test two sessions, add/remove, pause/resume, cancel, defaults and reboot. Require persistent intended state and denied unauthorized changes. | Shared application dialog and live discovery. |
| SUNPRINT-04 · application printing | 02B, SDK and native document rendering. Deliver six UI components with reader and second client. | Bind preview, destination and job to one snapshot and grant. | Test keyboard, light/dark, small screen, both decorations, cancellation, stale preview and repeated close. Require expected pages, one submission and released resources. | Toolkit ABI and hardware. |
| SUNPRINT-05A · outbound IPPS | 02B, qualified TCP, DNS, HTTP POST, certificate policy and network worker. Manual endpoints, capabilities, submission, polling and cancellation. | Endpoint allowlist, strict TLS, reply bounds and unknown-outcome holds. | Use isolated deterministic printer emulator, bad chains, timeouts, redirects and reconnects. Require byte-exact receipt, no unintended egress and no duplicate retry. | Discovery, sharing, blanket Everywhere claim. |
| SUNPRINT-05B · driverless profiles | 05A, qualified raster worker and separately gated UDP/mDNS provider. Negotiate formats, media and discovery. | Bound raster expansion and TXT records, require enrollment approval. | Isolated virtual network and conformance fixtures. Verify PDF/PWG selection, page geometry, expiry, hostile records and unsupported options. Report tested IPP Everywhere subset only. | Automatic enrollment, certification and inbound sharing. |
| SUNPRINT-06 · physical transport | 05A, USB owner and class-specific lease, mock first then authorized lab devices. Implement class 07 status, bulk transfer and supported IPP-over-USB profiles. | Exclusive scoped interface, disconnect revocation, no controller grant to printd. | Test mock and lab device, stalls, unplug/replug, cancellation, competing clients and unrelated HID/storage. Require verified output, stable status and no stale transfers. | Legacy vendor stacks and raw guest access. |
| CHRONOS-PRINT-01 · DOS text | 02C, Chronos virtual device and bridge as above. | Host consent, session-bound sink and stream limits. | Run DOS fixtures for BIOS, PRN, LPT1, direct strobe, CP437, FF, busy/error and abnormal exit. Require exact virtual pages, one job per boundary and zero hardware or path authority. | Raw legacy command interpreters. |
| SUNPRINT-07 · optional sharing | 05A, server TLS, scoped principal delegation, firewall and independent gateway lifecycle. | Off by default, explicit interfaces, authentication, rate limits and revocation. | Isolated client/server, denied anonymous and cross-user requests, restart, disable and verify ports close. Require attributable jobs and no route to administrative IPC. | Public deployment and legacy LPD. |
| SUNPRINT-08 · client compatibility | 04, selected client import inventory, local delegation and compatibility adapter. | Preserve caller identity and reject unsupported operations. | Run pinned real Qt, GTK and CLI samples, compare options, errors and job ownership against reference transcripts. Publish only tested API/ABI coverage. | Universal libcups, driver and config parity. |

**Next decision.** Start 01 with the existing fixture and proof of
authenticated local caller identity. If the service cannot distinguish two
users or a recycled process, keep submission disabled. Preserve the codec
result independently of that gate.
