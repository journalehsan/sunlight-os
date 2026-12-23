# SUNLIGHT-RUN-01 — Desktop Run

Run continues to use [sunlight-runner](../../services/sunlight-runner/src/main.rs),
installed as `/bin/sunlight-runner` with its existing `/usr/bin` compatibility
entry. The [results ledger](sunlight-run-01-results.json) separates source
findings from hosted checks and disposable native guest evidence.

## Existing implementation and changes

| Area | Before | Current path |
| --- | --- | --- |
| Shortcut | Display handled Super+R and Ctrl+Space and spawned a process on every press. | The shortcuts are consumed by Display. It raises a tracked Run window or queues the request to the authenticated desktop shell. Vortex starts Run as the signed-in account. The shell's pending PID guard covers repeated presses before window creation. Display accepts the tracking message only from the authenticated shell; it confers no launch authority. |
| UI | One 420×180 dark compact-close window, MiniType text input, placeholder Browse, and an error notification followed by closure. | A centered 520×332 logical dialog uses native TextInput, buttons, Checkbox, MiniType, shared icon and light/dark palettes. Suggestions have a reserved footprint. The dialog retains input on error and uses the existing native file picker. Display's Dialog parent focus restores the underlying window when Run closes. |
| Input | Enter used the ASCII whitespace splitter. Ctrl+A and clipboard operations came from TextInput. | Run lexes only argv. Single and double quotes, empty arguments and quoted Unicode paths work, and completion rewrites only the executable token. No expansion of arguments, command substitution, pipes, redirection, or shell evaluation occurs. Ctrl+A and clipboard keep using TextInput. |
| Resolution | Registry IDs and aliases take precedence, followed by absolute paths or `/bin`, `/usr/bin`, and `/usr/sbin`; `sun_exec` called native spawn. | Same registry, order and spawn path. The resolver reports permission failure separately from missing paths where native errno preserves that distinction. The ordinary process result is still governed by the existing loader, VFS and session checks. |
| Administration | The checkbox refused launch without requesting credentials. | Checkbox and Ctrl+Shift+Enter both set an explicit request. Run resolves the command for feedback, then refuses it inline. The request never starts an ordinary child as a fallback. |

`sshl` is the native shell and `sh` is its existing supported alias; neither
rewrites `ssh`. Native Terminal and supported terminal bundles retain their
existing `sun_exec` route, including the typed Terminal app argument for
Helios terminal bundles. Arbitrary native executables still use direct argv
and spawn; Run does not invent a native PTY command adapter or invoke a shell
to route them. A launcher's registry label or local stat result is discovery
metadata and cannot attest the executable image to a privilege broker.

## Completion and history

The compiled application registry is the immutable index for names and
aliases. The per-dialog worker checks availability against the live VFS and
reads at most 384 directory records per directory. A monotonic request number
discards out-of-order results. The worker waits on a futex between jobs and
shares the dialog's lifetime. Native VFS calls run in the worker, not in the
UI loop. The suggested paths come from the session's own namespace. The
worker checks effective mode conservatively and verifies child directories
with a VFS listing and readable files with a normal VFS open; supplementary
group-only entries may be omitted. It never runs a command to infer a
suggestion. Unicode names transit as UTF-8; non-UTF-8 VFS names are omitted.

Mutable directory data is read afresh for each query. The UI discards the
previous list on edit, focus loss, or dismissal, so neither an old mount
inventory nor an application availability snapshot becomes a durable cache.
An inventory change while a list is still visible is observed on the next
query. Default Display advertises 1× scaling; Run uses its fixed-point size
contract and maps pointer positions to logical client units. A non-1×
compositor and live mount notification path require independent qualification.

KV key `account:<uid>:run.recent.v1` uses verified caller credentials,
existing namespace checks and existing key ACLs. The record holds at most 20
distinct, successful trusted executable identifiers. It retains neither
arguments nor arbitrary filesystem names, arguments entered in Browse,
errors, authentication data, nor an administration bit. Up on an empty
input opens recent applications. Clear history replaces the visible record
with an empty value; it is not secure erasure of an append log, which never
receives the typed command. Persistence is inherited from the existing
[KV backend](../filesystems/vfs-persistent-kv-migration.md); ordinary tmpfs
logs are boot-scoped. If KV is unavailable, ordinary app launch continues.

## Authorization compatibility

| Requested operation | Authority and outcome |
| --- | --- |
| Ordinary app launch | Existing resolver maps the name; the native loader starts the child in the signed-in session's context. VFS applies the existing credentials and policy. No consent or new right is requested. |
| RunAs identity selection | [UAC-VFS-02](sunlight-uac-vfs-02.md) is a console qualification profile. The trusted frontend lets a reauthenticated administrator choose an existing ordinary UID/GID for an approved embedded applet. No desktop endpoint, root target, or elevation of an ordinary user exists in this flow. |
| Scoped administrative process launch | Desktop Run refuses on Alpha and on the RunAs qualification profile. There is no approved process capability profile protocol in this milestone. |
| Single filesystem operation | Filesystem consent is scoped to a VFS operation and its verified object. The concurrent qualification path is separately gated. Run does not present file-operation consent as process authorization or submit requests on that protocol. |

## UAC-GUI-01 prerequisites

1. Define a versioned, system-owned policy catalog mapping immutable application
   identity and image provenance to allowed operations and bounded rights.
   App manifests, registry text, executable filenames, and a checked box
   must carry no authority. Establish behavior for unsigned or mutable images.
2. Admit a requester through an authenticated, session-scoped UAC endpoint.
   Bind the request to the kernel's PID, process incarnation, VM generation,
   actual account membership and current session epoch. Pin the exact loader
   image and relevant arguments across consent and publication to prevent
   replacement or replay.
3. Build a trusted UAC surface with compositor-owned focus and authentic input.
   Present verified publisher/application, purpose, requested right, target,
   and identity where applicable. Route credentials directly to UAC, with
   cancel, deny, timeout, logout and broker restart paths. Run only sends a
   typed request and handles broker outcomes.
4. Consume a single-use broker grant at native process publication. Recheck
   the policy, image, session and lifetime lease at the point of use. Publish
   only the scoped rights with an explicit descriptor, environment and IPC
   inheritance contract; define revocation and process cleanup. Preserve the
   existing ordinary launch path and keep blanket root execution disabled.
5. For file consent, VFS owns target resolution and validation. Bind the
   operation to the verified object (or verified parent and leaf), namespace
   and mount generations, requester and deadline. Consume on an exact retry
   and recheck replacement, remount and teardown. This flow must never grant a
   process profile.
6. Qualify both ordinary and opt-in builds, including spoofed labels and
   mutable executables, cancellation and denial, grant expiry and replay,
   focus and input ownership, storage remounts, broker/session restart, and
   native resource settlement, before enabling a new Alpha policy.

## Native verification

[Before](sunlight-run-01-evidence/before.png) and
[after](sunlight-run-01-evidence/initial-dark.png) were captured from
disposable QEMU guests. The full replay at 1280×800 exercised the display
shortcuts, keyboard completion, Calculator, quoted absolute Terminal launch,
history reopen and clear, Browse cancellation, both administrative request
controls, and the inline invalid command error. Run and its worker reaped
after each of the seven invocations. At
[1024×768](sunlight-run-01-evidence/1024x768.png),
[1280×720](sunlight-run-01-evidence/1280x720.png), and
[1920×1080](sunlight-run-01-evidence/1920x1080.png), the dialog was captured
and closed through native input.

The same guest produced captures for
[light mode](sunlight-run-01-evidence/initial-light.png),
[executable results](sunlight-run-01-evidence/executable-autocomplete.png),
[directory results](sunlight-run-01-evidence/directory-autocomplete.png),
[administrative checkbox](sunlight-run-01-evidence/admin-selected.png),
[authorization refusal](sunlight-run-01-evidence/authorization-unavailable.png),
and [invalid command](sunlight-run-01-evidence/invalid-command.png).

The 1280×800 replay recorded 70 ms from Vortex launch dispatch to Display's
first visible marker on the first invocation and 30–150 ms on later new
invocations. The first observed suggestion took 220 ms; suggestions that
appeared across the replay took 30–360 ms from the initiating edit to client
receipt. These are guest timestamps, with 10 ms clock granularity, and do
not measure panel scanout. Reaping reclaimed 341 user frames and 10 page
tables for each Run owner in this replay. The reap count does not measure
visible RSS. Key-to-pixel latency and inactive CPU time were not sampled.
Two-account history isolation, live SSH, native paths containing spaces and
actual HiDPI remain unqualified.

Reproduce with `./tools/build.sh --release target/run-01/replay`, then
`python3 tools/test_run_dialog.py target/run-01/replay.iso target/run-01/replay-full --full`.
The full run uses Pillow to locate the native software cursor in frames
before sending PS/2 clicks. Use `--resolution WIDTHxHEIGHT` for the separate
VirtIO GPU resolution smoke. The harness uses the ordinary ISO, no network,
and no writable guest disk.
