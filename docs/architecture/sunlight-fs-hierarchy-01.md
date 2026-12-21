# SUNLIGHT-FS-HIERARCHY-01 — Native runtime hierarchy

The first cleanup removes the installed `/sunlight-utils` and
`/sunlight-net-utils` directories. Their applets remain available at base
command paths. The public applet mapping feeds RAMFS and the native loader
from one source, with no new physical ELF payloads. The source crates,
bootstrap paths, application bundles, persistent state and storage policy
retain their existing roles.

See the [canonical hierarchy](sunlight-filesystem-hierarchy.md),
[installation contract](sunlight-installation-manifest.md), and
[results ledger](sunlight-fs-hierarchy-01-results.json). Raw evidence,
per-object metadata, recursive trees, screenshots, reproduction helpers and
failed attempts are in [target/fs-hierarchy-01](../../target/fs-hierarchy-01/).

## Inventory and ownership

- **Firmware and staging.** `tools/build.sh` stages workspace ELFs for the
  configured native target; `kernel/build.rs` stages additional embedded
  work in its output directory. These are host paths. The hybrid ISO script
  installs Limine and the kernel to firmware media, with an optional
  resource module. Neither layout defines native `/bin`.
- **Installed seed.** `sunlight-fs/src/ramfs.rs` declares startup paths,
  permissions, ownership, inline text and included data. The embedded path
  seeds memory-backed VFS; the module path imports the same logical seed
  from `SUNRES01`. The build-time packer validates the decoded names,
  lengths, permissions and bytes against that seed. The paired guest
  census walks the live namespace using paged native directory reads and
  stat, independent of `ls`. It records stat refusals and stops at the
  protected boot, state and test media mount boundaries. Helios virtual
  namespaces and later user mounts are outside this native tree.
- **Executable acquisition.** The embedded spawn table is a separate
  contract from VFS visibility. A marker's native stat length measures the
  marker, not the size of the executable the loader maps. Startup and
  direct native callers may use resolver spellings that have no VFS
  entry. Actual file-backed SunApps and admitted volumes use the existing
  VFS acquisition path. Bindings for signed-in launch, service identity
  and elevation remain at their original owners.
- **Boot and desktop.** Init applies fstab and supervises early service
  startup; sunlightd consumes service units, with overrides and distinct
  registration names. The application registry and SunApp discovery
  own the existing shell, desktop and runner launch contracts. Runner
  fallback and xargs use the same base directory order as native
  SunShell; application IDs still take the existing registry route.
- **State and compatibility.** `/tmp` and private `/run` are volatile.
  Existing protected `/boot`, `/state` and admitted `/mnt` are mount
  boundaries with separate authorization. Helios uses its existing ABI,
  executable admission rules and virtual paths. It may see different
  devices or virtual entries from the native census. No mount or
  persistent data was moved.

The census and recorded seed inventories distinguish files, directories,
launch markers, real bundle payloads and runtime objects. Boot service
dependencies for paths outside the migrated rows are cross-referenced by the
[service inventory](../services/sunlightd-d35-inventory.json), the historical
[CLI inventory](sunlight-cli-inventory.md), and the
[Helios namespace audit](../Helios_LinuxCompat/filesystem-namespace.md).
An unlabelled runtime file in the census is not evidence of a new
boot artifact or of durable backing.

## Classification and compatibility

| Installed destination | Scope |
| --- | --- |
| `/bin` | Essential commands, shell and existing compatibility names. Existing applets such as `ls`, `cat`, `cp`, `mv`, `rm`, `mkdir`, `echo` and `pwd` keep their entrypoints. Existing Shell built-ins retain precedence. `mktemp` now has a canonical resolver entry for the installed marker and uses its former multicall implementation. |
| `/usr/bin` | `free`, `ping`, `hostname`, and existing `wget`, `curl`, `dig`, `nslookup`, `netstat`, `ss`, `traceroute` command spellings. The last seven are placeholders and retain their existing nonzero status. `fetch` and `top` already have seed entries here; retain their `/bin` compatibility during this slice. |
| `/usr/sbin` | `ifconfig`, `arp`, `dhclient`. `ifconfig` stays a net-service report; the other two retain placeholder behavior. `storagectl`, `networkctl`, `resolvectl` and the other management families retain current paths until their consumers and elevation contracts are qualified. |
| `/sbin`, `/usr/libexec` | Existing service/bootstrap entrypoints stay put; no helpers moved here. |
| Not installed by this change | Commands absent in UX-00, including `tree`, `du`, `df`, `fsck`, `mount`, and `umount`. This milestone adds no applet implementation. |

The removed prefixes are the actual artifact-oriented runtime names,
`/sunlight-utils` and `/sunlight-net-utils`; there is no separate installed
`/network-utils` tree. Existing `/bin` lookups, resolver aliases and legacy
multicall `argv[0]` dispatch are independent of physical packaging. The
removed stat-visible names should be replaced with the canonical path in
scripts that probe them. Existing direct loader aliases intentionally
remain, including `runas`'s `/bin/<name>` requests. No UAC prefix was added.
The baseline resolver and shell source inventories did not reveal an active
tracked launcher consuming the removed top-level utility directories.

Making the existing `/usr` and `/sbin` parent directories explicit exposes
existing seed subtrees and stubs as well as the moved names. This explains
why counts from recursive guest enumeration and counts from the static seed
can move in different directions. Additional legacy resolver aliases,
fixture payloads under `/tests`, mixed helpers, and unrelated bundle
suffixes are follow-up items. Do not remove a stub solely because its ELF
matches another entry. A path may be part of boot, application discovery
or fixture lookup.

## Qualification and readiness

The KVM2 production release reached the desktop and Terminal, executed
read-only commands by PATH and by absolute and relative path, executed
`/bin/sh` scripts with pipes and redirection, ran the Helios `hello-linux`
smoke, and closed Calculator, Files and Terminal through normal window
lifecycle. A separate run opened Files at `/usr/sbin`, captured Edit's
Open File picker, dismissed it, and verified Edit's close and process
settlement. The final KVM2, KVM4 and Q35 OVMF guests reached ACPI S5,
and QEMU exited successfully. The
optional resource-module and demand-stack guest also reached S5. It matched
the ordinary guest's metadata on all 572 observed seed paths in scope.

| Comparison | Baseline KVM2 | Final KVM2 |
| --- | ---: | ---: |
| Visible files in the paged census | 398 | 438 |
| Visible directories in the paged census | 131 | 146 |
| ISO bytes | 308,938,752 | 313,925,632 |
| Kernel ELF bytes | 305,079,280 | 309,789,680 |
| Boot RAMFS file data, reported KiB | 90,876 | 90,876 |
| Tracked resident memory during the scripted report, MiB | 604 | 610 |

The baseline is the preserved UX-01A release artifact; the candidate was
built and packaged in this milestone. The ISO and memory differences
include build and packaging variation. They do not isolate the cost of the
hierarchy change. The underlying seed change is 42 fewer files and two
more directories, saving 1,808 bytes of serialized inventory by source
accounting. The increase in the *visible* file count comes from creating
missing parent directories. The two migrated multicall payloads measure
168,496 and 20,984 bytes; each occurs once by exact byte match in both
kernel images. Module storage deduplicates equal data independently.

All 56 mapped before-path observations had a corresponding installed
destination. The automated basename comparison found no losses in the
standard command directories. Six protected `/etc/sunlight` paths refused
guest stat in both images. Those refusals and the mounts omitted by the
probe are recorded alongside the packer's seed inventory. The census does
not establish that all mounted files or all resolver-only executable
spellings were enumerated or invoked.

Five clock brackets per command measured median elapsed milliseconds:
no-op 50→60, absolute `uname` 110→130, bare `uname` 120→130,
`free` 110→120, and `ifconfig` 110→170. These brackets include shell
dispatch, starting and waiting for a process, I/O and the timing probes.
They do not isolate lookup or first-instruction startup latency. They
show no measured speedup. RAMFS runtime metadata is still accounted
inside kernel heap; paired settled physical memory was not measured.

The focused hosted filesystem suite passed (149 tests), as did the
focused xargs suite (4 tests). The broader utility suite reported failures
and stalled tests outside the touched xargs path; the log remains in the
evidence directory. Qualification is partial: no full destructive or
administrative matrix was attempted, and no separate command completion or
non-root capability matrix was captured.

| Follow-up | Readiness decision |
| --- | --- |
| FS-HIERARCHY-02 | Ready for a service/helper dependency census. Hold relocation pending startup/resolver provenance, elevation and boot regression tests. |
| FS-HIERARCHY-03 | Ready for catalog and resource inventory. Hold bundle relocation pending Files, picker, SunApp and desktop launch/close parity. |
| FS-HIERARCHY-04 | Ready for planning. Hold data movement pending mount ownership, durable publication and service lifetime qualification. |
| FS-HIERARCHY-05 | Design only. Native SunFS execution, committed publication, scoped authorization, rollback and installer readiness remain gated by STORAGE-PERSISTENCE-02. |
