# SUNLIGHT-VFS-PATH-02 — Native Directory V1 consumers

Directory V1 is now the source of exact names for Files, the native picker,
SunShell completion, `ls` and `find`. The old syscall
and C ABI remain available. This is an additive consumer migration over the
[PATH-01 contracts](sunlight-vfs-path-01.md). [The results ledger](sunlight-vfs-path-02-results.json)
separates implementation, host tests and native observations. Replay inputs,
failed attempts and captures are in [the evidence directory](../../target/vfs-path-02/).

## Consumer inventory

Path limits below exclude the terminating NUL. “Legacy” means an exact row
through 64 bytes; a longer row fails the page. Unless a caller supplies an
ordinal, a legacy read provides at most 51 rows per service call, even when
the caller declares a larger array. Desktop discovery and state discovery use
different owners and are not new sources of execution or file authority.

| Consumer and entry point | Interface and names | Path storage and allocation | Continuation, errors and compatibility |
| --- | --- | --- | --- |
| [Files listing and properties](../../sunlight-files/src/main.rs) | V1, exact 255 bytes; visual truncation is applied only to labels | 511 bytes in UI; retained VFS canonical directory resolve; one page plus fallible bounded listing, 4,096 real entries; Properties has a shallow count cap | Continues to EOF; filters FAT dot rows before the cap; reports unavailable/over-limit listings; selection, navigation, properties and copy use the full entry. Associated-app launch retains its 255-byte argument limit. Files has Copy and Cut/Paste; no dedicated inline rename UI was added. |
| [Shared File Ops](../../sunlight-libc/src/file_ops.rs) and Vortex desktop items | V1 exact rows; Vortex continues using the existing shared collector | 4,095-byte paths in File Ops; transfer planning retains 8,192 nodes and 64 depth; entries and planned paths are heap backed | Pages to EOF and fails on limits instead of clipping; moves still call atomic no-replace; file copies still create exclusively; generated copy names that exceed 255 fail explicitly. Vortex's downstream launch path limits remain. |
| [dialogd](../../services/sunlight-dialogd/src/main.rs) and [dialog client](../../sunlight-dialogs/src/lib.rs) | V1, exact 255 bytes; filters use the complete name/extension | 511-byte picker paths; worker keeps up to 96 rows and one 4 KiB page; selected result has a length-counted UTF-8 payload in existing SHM | Continues until EOF or the explicit UI cap; read failures and overlong joins yield status, never a different selection. Consumer limits still apply: Edit retains a 255-byte app path, Melody Mina has its own open/decoder path, Writer and Document Viewer have separate clients. Light Lens uses a launch path and sibling discovery; no dialogd file-picker entry was found there. |
| [SunShell](../../sunshell/src/completion.rs) and [Terminal](../../services/sunlight-terminal/src/main.rs) | V1, exact byte prefix matching, one common candidate, directory suffix; executable candidates checked with stat | 256-byte editing line, including shell syntax/escaping; one V1 page, bounded token and common-prefix strings; terminal keeps editing state | Scans CWD-relative or absolute folders and live PATH entries; no result on unsupported shell syntax or a failed scan. Finds a UTF-8-safe common prefix when ambiguous. Terminal sends a bounded completion-only request and accepts the matching response while the line is current; foreground app input retains its PTY route. No shell execution or authorization rules changed. Legacy console TTY has separate local editing and no completion client. |
| [`ls`](../../sunlight-utils/src/ls.rs), [`find`](../../sunlight-utils/src/find.rs), [`rm`](../../sunlight-utils/src/main.rs) | V1, exact 255-byte rows for enumeration; file removal uses extended stat/unlink | 4,095-byte internal pathname storage; applet argument ingress remains shorter; fixed page and bounded DFS state. No directory-sized allocation | `ls` and `find` advance by record count; `find` resumes a parent's ordinal after descent. The retained unlink route rejects directories and there is no directory removal syscall. `rm -r` therefore refuses a directory before removing its children. |
| [Application catalog](../../services/sunlight-sessiond/src/config_ops.rs), [launch resolver](../../sunlight-libc/src/sun_exec.rs) | Sessiond legacy one page, 24 slots, validated bundle names; launch resolver uses fixed catalog/prefix/stat, no directory scan | Fixed catalog and legacy path budgets | Catalog returns empty on read failure; bounded admission is session policy and is left alone. No separate native package enumeration found in runtime installation; installation manifest is build-time input. |
| [Wallpaper](../../sunlight-wallpaper/src/lib.rs), [thumbnail cache](../../services/sunlight-thumbd/src/main.rs) | Legacy one page (64/32 slots); wallpaper candidates use existing ASCII representation; thumbd scans generated cache names | Legacy paths, bounded stack arrays; wallpaper appends presentation records to a vector | Skip failed source/cache scan; no continuation. No wallpaper or cache policy changes. |
| [Vortex mount/trash counts](../../services/sunlight-vortex-shell/src/main.rs), [storagectl mount fallback](../../sunlight-utils/src/bin/storagectl.rs) | Legacy one page; internal mount names and trash metadata/counts | Short paths and fixed arrays; distinct storage inventory route remains authoritative | Vortex skips errors; storagectl propagates fallback failure. No enumeration or access policy changes for these internal control paths. |
| [Melody library](../../melody-mina/src/library.rs), [Light Lens siblings](../../sunlight-light-lens/src/main.rs), [Chronos drive scan](../../sunlight-chronos/src/main.rs) | Legacy one page with 64, 160 and 64 caller slots respectively; separate from picker replies | Legacy 255-byte I/O; bounded arrays and application-specific collection | Fail or skip discovery on read errors; no continuation. Chronos separately applies DOS compatibility naming. |
| [Voice recorder cleanup](../../sunlight-voice-recorder/src/worker.rs), [Secret store](../../sunlight-libc/src/secret_store.rs), [Wise Owl index](../../wiseowl-index/src/bin_parts/wiseowl-indexd-native-body.rs), [MemoryDB](../../wiseowl-memorydb/src/bin_parts/wiseowl-memorydb-native-body.rs) | Legacy generated/temp or private-state names, plus indexed files | Legacy path caps, fixed pages; retained results separately allocated by the consumer | Recorder cleanup and MemoryDB directory adapter page by ordinal and propagate listing failures; secret/index and MemoryDB segment summary use a single bounded read. Private filename and subsystem policies remain unchanged. |
| [Native C SDK](../../sunlight-libc/src/dirent.rs), [native Rust std](../../tools/native-std/overlay/fs/sunlightos.rs), Helios | C legacy 64 or opt-in V1 255 names; native Rust std overlay still reports unsupported for `read_dir`; Helios uses descriptor `getdents64` | C legacy uses 255-byte path ingress; V1 has one allocation for 4,096-byte pathname, page and row; Linux path and FD admission remain separate | Both native C APIs distinguish error from EOF; existing binaries stay ABI compatible. Hosted Rust reads are OS APIs, not native syscall consumers. |

## Identity and resource bounds

All migrating readers share the existing syscall and row decoder; the libc
visitor reuses one page, advances on decoded rows, and stops explicitly on
error, EOF or the caller's cap. Each service request bounds its reply vector
to 4,096 bytes. It owns no persistent enumeration descriptor. Ordinary
descriptor and mount settlement must still be verified independently.

The fixed owned SDK row is 272 bytes on x86-64. A maximal Files vector
therefore contains 1,114,112 bytes of row storage, plus the selection and
sort scratch and possible old/new vector overlap on refresh. A picker
collection of 96 rows uses 26,112 bytes, plus the displayed row vector.
The visitor uses a caller-owned 4,096-byte page plus 4,096 bytes of C string
scratch; those capacities describe storage, not measured stack high-water.
No tmpfs index, quota, service heap or kernel stack configuration was changed.
Matched timings and counts are recorded separately from allocator/stack
high-water measurements.

## Rename budget and PATH-03 design

File transport op 21 has a 4,272-byte frame: 22 eight-byte header words
(176 bytes) and 4,096 payload bytes. Rename encodes source text, one embedded
NUL delimiter, then target text. The individual input terminators do not
cross as separate bytes. The sum of the two text lengths may be at most
4,095 bytes; equal length operands can each be at most 2,047 bytes. Two
4,095-byte operands would require 8,191 payload bytes in that encoding.
The current native libc and kernel reject overflow before dispatch. No
second operation is attempted after a failed atomic rename.

Defer extended pairs to **SUNLIGHT-VFS-PATH-03**. Use an additive versioned
operation over the existing authenticated shared-memory/copied-request
mechanisms. Carry two explicit little-endian `u16` lengths followed by
exact path bytes (8,194 bytes maximum for paths plus lengths). Copy into one
bounded immutable kernel-owned request before publishing the retained
receipt; validate length, UTF-8, absence of embedded NUL and process/root
identity. The ordinary file RPC may reference that copied object while the
existing service owns the single atomic mutation and both permission checks.
Preserve no-replace, cross-mount errors, continuation cleanup and the old
frame. Do not assemble independently authenticated mutation requests or widen
the common frame. Review copied-object lifetime, cancellation, revalidation,
resource charging and no-partial-mutation behavior with both boundary paths.

## Backend boundaries and acceptance

| Backend | Readiness boundary |
| --- | --- |
| RAMFS | Ordinary embedded seed and retained tmpfs share machinery; unchanged boot resource paths. |
| Retained tmpfs | 255-byte names and exercised 4,095-byte single paths from PATH-01, subject to inode/arena limits and consumer path budgets. |
| FAT | V1 can return long entries and paginate large directories. Exact open remains subject to the 128-byte filesystem-local retained locator and FAT's ASCII LFN support or addressable 8.3 alias. No writable admission or Unicode codec changes. |
| Resource-backed filesystems | PATH-01 mounted host archive evidence; a module-profile guest is an independent control. |
| SunFS | Engine remains at 64-byte admission with its existing tree and codec. No on-disk changes and no dependency on SunFS deployment. |

Readiness is evaluated per row in the ledger. The presentation decision
for **SUNLIGHT-UTILS-UX-01B** concerns `ls` enumeration, terminal failure,
bounded storage and unchanged machine-oriented output. Application launch
budgets, picker qualification, unsupported FAT mutations, rename pairs and
SunFS deployment are independent decisions.

The refreshed KVM2 release counted 512 tmpfs entries through native
`find`, and `ls` returned both shared-prefix FAT names and 4,096 files
in the large directory. The two C ABI probes and Helios exact-name
`getdents64` probe passed. FAT scans delivered 4,098 rows including dot
rows in 30 V1 versus 82 legacy requests including EOF; tmpfs delivered
512 rows in 5 versus 12. Across the KVM2 CLI samples the first page was
usually below the 10 ms clock resolution. The collector keeps raw
per-iteration latencies in nanoseconds.

The independent Files guest loaded 10 mixed names, 128 and 512 tmpfs
entries, 4,096 FAT entries and the FAT shared-prefix pair. It navigated
into the nested folder, opened the B file with the independent content
marker, then detached and reaped each window, including a relaunch. After a heavier combined
CLI and desktop workload, Files instead reported an explicit allocation
failure. No allocator or quota limit was raised; sustained mixed-workload
readiness remains open. Edit canceled and reopened the picker, selected
the B name from the shared-prefix fixture and displayed the independent
`PATH02 distinct B` content marker. Full picker client coverage and UI
operation coverage remain separate from those observations.

KVM2 CLI, Files and Edit, and the KVM4 and Q35/OVMF CLI controls reached
ACPI S5 with zero file descriptions, references and active storage
leases. The final refusal image reported unsupported directory removal,
exited nonzero, and left all 512 child entries present. Shutdown then
discarded the disposable tmpfs.
