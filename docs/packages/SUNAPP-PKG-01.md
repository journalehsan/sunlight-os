# SUNAPP-PKG-01 — Native SunApp package CLI

This document records the SUNAPP-PKG-01 checkout and its qualification state.
For new ports, follow the current
[SunApp-First Distribution Policy](SUNAPP-FIRST-DISTRIBUTION.md) and the later
[installation](SUNAPP-INSTALL-01.md) and
[repository](SUNAPP-REPO-02.md) ledgers. Historical boot-seeded examples below
describe existing inventory; they are not a packaging path for new optional
applications.

**PARTIAL.** `sunpkg` can inspect local SunApp directories and list bundles by
scope. Both install scopes return exit 3 because this checkout has no native
SunApp installer contract. System installation also needs an authorized SM
publication contract. The qualification ledger records each result and the
running guest identity. [Machine-readable results](SUNAPP-PKG-01-results.json)

## Architecture audit

| Contract | Status | Repository evidence |
|---|---|---|
| Bundle representation | Implemented | Format 1 is a directory ending in `.sunapp` with `Manifest.toml`. Git and btop use Helios with bundle-relative `Program/` executables. Chronos resolves DOS C-drive paths beneath `Program`. Native base-image descriptors such as Voice Recorder identify an executable supplied by the base image. [Git](../../Git.sunapp/Manifest.toml) · [btop](../../Btop.sunapp/Manifest.toml) · [Chronos](../../ChronosDosShell.sunapp/Manifest.toml) · [Voice Recorder](../../VoiceRecorder.sunapp/Manifest.toml) |
| SunApp installer | Missing | The similarly named `install_sunlightos` target is a retired simulation ending in a compile error. The host DevVM installer copies base boot assets. Neither exposes guest application installation IPC, progress, cancellation, staging, or a bundle publication receipt. The SunFS installation document describes a future contract. [Retired guest target](../../services/install_sunlightos/src/main.rs) · [Host installation architecture](../architecture/sunlight-inst-1.md) · [SunFS contract](../audit/sunfs/sfs-3/sunapp-installation-contract.md) |
| SM protected storage broker | Partial for this use | The native `sm` endpoint serves bounded shared-memory reads, writes, appends, directory creation, and content clearing under a fixed whitelist. Its block-grant table serves a separate mount and storage lifecycle. `/Applications` falls outside the path whitelist. The path API lacks a UAC-bound grant and atomic directory publication. Adding a whitelist entry would give callers of that API access without proving a specific installation consent or preserving atomicity. [Path service](../../services/sunlight-sm/src/main.rs) · [Block grants](../../services/sunlight-sm/src/block.rs) |
| VFS | Implemented with backend limits | Native libc issues ordinary filesystem calls under kernel credentials. The normal runtime namespace is owned by ring-3 VFS. It has read access, enumeration, and namespace operations with backend and authorization limits. The base applications live on the boot-seeded namespace. The policy defaults to immutable root outside admitted writable scopes, and broad root capabilities are refused. [Runtime service](../../services/vfs_server/src/main.rs) · [VFS policy](../../sunlight-fs/src/policy.rs) · [VFS ownership](../architecture/ownership-boundaries.md) |
| UAC and identity | Existing, package authorization missing | UAC verifies credentials and binds grants to the authenticated caller and the particular operation. Native `runas` command grants use a fixed command set. The feature-gated VFS consent flow has its own broker and bounded request contract. Neither supplies a SunApp installation grant to SM. Session Manager publishes account session identity. For read-only lookup, `sunpkg` uses the caller UID from native libc and the home field in protected `/etc/passwd`. [UAC](../../services/sunlight-uac/src/bin/uac_service.rs) · [Command grant](../../services/sunlight-uac/src/bin/runas_authorize/mod.rs) · [VFS consent](../../ipc/src/vfs_consent.rs) · [Sessions](../../services/sunlight-sessiond/src/main.rs) · [Home lookup](../../sunlight-libc/src/account.rs) |
| Registration and discovery | Partial | Vortex Start and Search know shipped applications through their application entries. SunExec has a static registry, checks the registered bundle path and ownership for Helios, and supplies terminal aliases. Sessiond scans the system root for eligible startup entries under a separate policy. No runtime registration or two-scope desktop discovery contract was found. [Vortex Start](../../services/sunlight-vortex-shell/src/start_menu.rs) · [SunExec](../../sunlight-libc/src/sun_exec.rs) · [Session catalog](../../services/sunlight-sessiond/src/config_ops.rs) |
| Shell command resolution | Implemented for shipped bundles | SunShell checks its executable search path before the registered terminal alias for bare names. Git and btop reach the SunExec Helios entries. Explicit bundle launches use their applicable runtime rules. The public utility mapping places `sunpkg` in the existing `/usr/bin` search path. [Shell](../../sunshell/src/main.rs) · [Installation table](../../sunlight-fs/src/utility_installations.rs) · [Historical Git and btop evidence](../apps/helios-git-sunapp.md) |
| Installed storage | Partial | Shipped SunApps reappear from the base image at boot. Changes to ordinary tmpfs directories are volatile. The protected boot image, trusted state, and optional private FAT user-data attachments have separate lifecycles. The qualified private FAT mount synthesizes non-executable files and is scoped under `/mnt`. A durable, executable package namespace still needs qualification. [Storage audit](../architecture/sunlight-storage-persistence-02.md) · [Private data mount](../apps/helios-git-authorized-user-storage.md) |
| DevVM deployment and rollback | Implemented for existing selectors | Online app deployment selects a verified ELF bank for an admitted application and affects future launches. Those selectors do not cover the public utility binary or arbitrary SunApps. Base deploy/recover handles the boot generation separately. [Independent loader](../architecture/sunlight-devvm-02a.md) · [Base lifecycle](../architecture/sunlight-devvm-01.md) |

### Publication and ownership

The actual publication path for Git and btop starts at build time.
`sunlight-fs::INITRAMFS` declares their manifests, executables, resources,
owners, and modes under `/Applications`. The embedded profile carries those
entries in the image. The module profile passes the same inventory through
the SUNRES01 packer. Boot seeds the runtime namespace, and VFS serves the
resulting files. This is base-image publication. It has no application install
request or UAC-to-SM handoff. [Seed inventory](../../sunlight-fs/src/ramfs.rs) ·
[Module packer](../../sunlight-fs/examples/pack_boot_resources.rs)

```mermaid
flowchart TD
    Base["Base-image build and update or recovery"] --> Seed["Embedded seed or SUNRES01"]
    Seed --> VFS["VFS runtime namespace"]
    VFS --> Discovery["Existing Vortex, SunExec and SunShell entries"]
    CLI["sunpkg"] --> Read["Inspect and list under caller credentials"]
    Read --> VFS
    CLI --> Refusal["Install exits 3 before filesystem or authorization work"]
    Client["Future installation client"] -. "missing request contract" .-> Installer["SunApp installer lifecycle"]
    Installer -. "system scope requires consent" .-> UAC["UAC authorization"]
    UAC -. "missing scoped publication grant" .-> SM["SM protected filesystem access"]
    SM -. "missing protected bundle transaction" .-> VFS
    Installer -. "user scope under authenticated home" .-> VFS
```

In the intended system flow, the installer would verify the selected source,
obtain authorization bound to the operation, source, caller and live session,
then use SM for the protected destination. VFS would own staging, retained
object identity, and publication mechanics. A per-user request would use
ordinary authenticated access beneath that user's trusted home, with no system
grant. Kernel ownership stays with IPC, capabilities, credentials and
isolation. The necessary handoff between these pieces is missing.

## Implemented command behavior

```sh
sunpkg --help
sunpkg --version
sunpkg inspect ./Git.sunapp
sunpkg list
sunpkg list --user
sunpkg list --system
sunpkg install ./Git.sunapp --user
sunpkg install ./Git.sunapp --system
```

`sunpkg` is an allocation-free applet in the existing `sunlight-utils` ELF.
The installed launcher is a root-owned `0755` marker. The shared utility table
feeds both resource profiles and the existing exact-path executable resolver.
Inspection reports ID, name, declared version, architecture, runtime, kind,
entry and source scope. A missing version displays as `undeclared` because
existing descriptors such as Qalculate omit it. Exit codes are 0 for success,
1 for read or metadata errors, 2 for usage errors and 3 for unavailable
installation. Omitting the install flag selects the requested user scope.
[CLI](../../sunlight-utils/src/sunpkg.rs) ·
[Runtime installation mapping](../architecture/sunlight-installation-manifest.md)

Listing enumerates visible bundle directories under `/Applications` and the
calling account's `Applications` directory. The caller's home and listing
directory must have the expected owner. A missing personal application
directory is an empty scope. An inaccessible or invalid entry produces a
diagnostic and nonzero status. Dot-prefixed directories are omitted. Each row
records its scope and path. Duplicate IDs in different scopes stay visible
as distinct rows, with the system scope displayed first. The list is an
inventory of readable, inspected directories. Vortex and SunShell continue to
use their existing resolution rules.

Inspection reuses SunExec's manifest field and entry rules for the supported
metadata. It checks the bundled executable's presence, x86-64 ELF header and
runtime marker for Helios, or presence of a DOS payload for Chronos. A native
absolute entry is reported as a base-image reference without opening the
referenced binary. This metadata reader covers the existing manifest subset.
Installer validation of full TOML, all resources and dependencies, full ABI
compatibility, payload digests and publisher authenticity is still required.
Current native VFS backends have no symlink objects. The applet requests
no-follow file opens, checks the opened object type and rejects traversal in
bundle entry paths. Installation through a mutable or redirected namespace
remains unqualified. [Inspection metadata](../../sunlight-libc/src/sun_exec/bundle_inspection.rs) ·
[VFS lookup](../../sunlight-fs/src/vfs/lookup.rs)

Both install scopes fail before reading the bundle, requesting elevation or
opening any mutation path. The applet holds no SM grants and has no SM, UAC, or
privileged VFS client. SM's policy, VFS's policy, UAC, and the kernel source are
unchanged. The existing SM block authorization and VFS policy tests passed.
This evidence establishes the absence of a package-specific bypass in this
change. It does not qualify an installation transaction.

## Qualification

| Result | Qualification |
|---|---|
| **PASS** | Six hosted package tests cover CLI parsing and exit codes, existing Git and btop manifests and ELF headers, Chronos and native entry layout, Qalculate metadata, malformed and oversized inputs, missing payload, wrong machine or ABI, denied reads, traversal, owner, paged listing, and duplicate IDs across scopes. The refused install paths made zero filesystem calls in the fixture. |
| **PASS** | All 141 libc library tests and six SM block authorization tests passed. The focused VFS policy tests and the embedded seed marker test passed. The production SUNRES01 packer verified round trips of 603 entries. |
| **PASS** | The x86-64 native release utility linked as a static ELF. The optional automatic icons build passed type checking. Size measurements use the ordinary utility release. |
| **PARTIAL** | Manifest, architecture and isolation checks cover inspection under hosted fixtures. Installer digest checks, admission, transactional cleanup, and the live multi-account path are outside that evidence. |
| **FAIL** | The broader hosted utilities suite reported failures in other applets and terminated with SIGTERM. A focused `wc::tests::one_line` rerun also failed. All package tests passed on their own. |
| **BLOCKED** | The installed and running DevVM matched generation 59, but the staged identity differed and `dev.sh verify` stopped at `build mismatch`. A separate interactive SSH attempt for baseline Git and btop checks stopped at `Permission denied (publickey)`. The independent app selector inventory has no utility slot. Installation, UAC and SM publication checks are additionally blocked by the missing runtime contracts. |
| **NOT_RUN** | Native inspect, listing, fresh GUI discovery and launch, newly installed Git or btop execution, UAC cancellation, cross-user install, failure injection, storage exhaustion, and resource settlement for this build. Historical shipped Git and btop runs are prior evidence. |

The stripped multicall ELF grew from 217,648 to 250,416 bytes, an increase of
32,768 bytes. The `size` text column grew from 211,877 to 243,381 bytes. Data
and BSS stayed at 24 and 12 bytes. The applet uses bounded read and output
buffers and adds no daemon. Native runtime memory and timing were not measured.

## Recommendations for SUNAPP-REPO-01

1. Establish the Ring 3 installer request and authorization contracts before
   adding remote install. Bind candidate bytes or retained source identity,
   destination scope, caller and session to the authorization and receipt.
   Qualify cancellation and denial before the first destination mutation.
2. Qualify generic SM-mediated protected writes and VFS publication on an
   admitted durable backend. Require a complete staged bundle, atomic
   publication and defined recovery after an interrupted or ambiguous result.
   Qualify owner-checked user publication through ordinary credentials.
3. Use the existing launch and discovery owners for runtime registration.
   Preserve existing command precedence. For a future duplicate across scopes,
   keep privileged resolution restricted to trusted system entries and let an
   ordinary user select a scoped bundle explicitly. Qualify persistence, working
   launch receipts and failure settlement on designated storage.
4. Make a remote repository an additional source of existing SunApp bundles.
   Verify integrity and publisher authenticity before delegating the same
   authorized installation request. Keep OS image update and recovery on the
   established base lifecycle.

## Local GNU PIE inspection

Use [this format-1 manifest](../../tools/helios-dynamic-elf/gnu/Manifest.toml)
for a terminal GNU x86-64 PIE. The runtime type remains helios. The explicit
abi value gnu-x86_64 selects a header check in place of HLNX01 for this
profile only. Inspection and local installation do not authenticate later
library opens or change the repository ABI filter. See the [runtime pin
and qualification limits](../architecture/GEEKBENCH-01.md).
